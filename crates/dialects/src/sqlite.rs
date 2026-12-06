//! The dialect of SQLite: the statements `sqlparser` misses (`statements`),
//! the role of its pragmas (`pragmas`), the files an `ATTACH` names
//! (`files`), and the comments of the `CREATE` statements its catalog keeps
//! (`comments`).

pub mod comments;
pub mod files;
pub mod pragmas;
pub(crate) mod statements;
