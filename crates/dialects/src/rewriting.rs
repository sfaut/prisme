//! Rewriting of the tokens of a text into a form `sqlparser` parses, before
//! they are parsed (`DialectRules::rewrite_tokens`): the primitives the
//! dialects rewrite with (`duckdb::tokens`). A token is read by its rank among
//! the tokens that are not whitespace; it is replaced or dropped, the tokens
//! keeping their place in the text: an error of the parser still names its
//! line and column.

use sqlparser::tokenizer::{Token, TokenWithSpan};

/// Rewriting of a text, token after token.
pub(crate) struct Rewriting {
    /// The tokens of the text, rewritten in place.
    tokens: Vec<TokenWithSpan>,
    /// Indexes of the tokens that are not whitespace, in order.
    significant: Vec<usize>,
    /// Tokens dropped.
    dropped: Vec<bool>,
}

impl Rewriting {
    /// Rewriting of `tokens`, nothing changed yet.
    pub(crate) fn new(tokens: Vec<TokenWithSpan>) -> Self {
        let significant = tokens
            .iter()
            .enumerate()
            .filter(|(_, token)| !matches!(token.token, Token::Whitespace(_)))
            .map(|(index, _)| index)
            .collect();
        let dropped = vec![false; tokens.len()];
        Self {
            tokens,
            significant,
            dropped,
        }
    }

    /// The tokens left, rewritten.
    pub(crate) fn finish(self) -> Vec<TokenWithSpan> {
        self.tokens
            .into_iter()
            .zip(self.dropped)
            .filter(|(_, dropped)| !dropped)
            .map(|(token, _)| token)
            .collect()
    }

    /// Number of significant tokens.
    pub(crate) fn len(&self) -> usize {
        self.significant.len()
    }

    /// The `k`th significant token, `Token::EOF` past the end.
    pub(crate) fn token(&self, k: usize) -> &Token {
        self.significant
            .get(k)
            .map_or(&Token::EOF, |&index| &self.tokens[index].token)
    }

    /// Is the `k`th significant token the unquoted word `word` (in any case)?
    pub(crate) fn word(&self, k: usize, word: &str) -> bool {
        matches!(self.token(k), Token::Word(w) if w.quote_style.is_none() && w.value.eq_ignore_ascii_case(word))
    }

    /// Do the `k`th and the next significant tokens touch, without
    /// whitespace between them?
    pub(crate) fn touching(&self, k: usize) -> bool {
        matches!(
            (self.significant.get(k), self.significant.get(k + 1)),
            (Some(&a), Some(&b)) if b == a + 1
        )
    }

    /// Drops the significant tokens `from..to`.
    pub(crate) fn drop(&mut self, from: usize, to: usize) {
        for k in from..to.min(self.significant.len()) {
            self.dropped[self.significant[k]] = true;
        }
    }

    /// Replaces the `k`th significant token by `token`, at its place.
    pub(crate) fn replace(&mut self, k: usize, token: Token) {
        let index = self.significant[k];
        self.tokens[index].token = token;
    }

    /// Significant position after the parentheses opened at `k`, balanced;
    /// `k` itself if no parenthesis opens there.
    pub(crate) fn after_parentheses(&self, k: usize) -> usize {
        if *self.token(k) != Token::LParen {
            return k;
        }
        let mut depth = 0usize;
        let mut k = k;
        while k < self.significant.len() {
            match self.token(k) {
                Token::LParen => depth += 1,
                Token::RParen => {
                    depth -= 1;
                    if depth == 0 {
                        return k + 1;
                    }
                }
                _ => {}
            }
            k += 1;
        }
        k
    }
}
