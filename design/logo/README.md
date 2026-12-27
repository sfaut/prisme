# Logo of Prisme

One folder per version of the logo, numbered and dated. A version is never changed: a new drawing
gets a new folder, and its line here.

| Version | Date | Status |
|---|---|---|
| [v1](v1-2026-12-27/) | 2026-12-27 | In use |

## Files of a version

- `board-logo.html`, `board-logo.png`: the board of the logo, in French: colors, construction,
  typography, monochromes, icons, sizes of the tab icon.
- `board-themed-editions.html`, `board-themed-editions.png`: the board of the 24 themed editions
  (seasons, holidays and events), in French. None is used by Prisme.
- `logo-light.svg`, `logo-dark.svg`: icon and name, for a light and a dark ground.
- `icon-light.svg`, `icon-dark.svg`: icon alone.

The boards were drawn on a canvas of Claude Design. The HTML files are the same pages, which open
in a browser; they load their fonts from Google Fonts. The PNG files are their rendering.

In the SVG files the name is an outline, so they need no font. It is set in
[Unbounded](https://github.com/googlefonts/unbounded) (SIL Open Font License 1.1), weight 500,
letter spacing -0.03 em, at 72 % of the frame of the icon.

## Where the logo is used

- Top bar: `web/src/components/top-bar/PrismeLogo.vue`.
- Icon of the tab: `web/public/favicon.svg` and `web/public/favicon.ico`.
- `README.md` of the repository.

The icon has a drawing of its own at 64, 48, 32, 24 and 16 px, on the board of the logo: its edges
fall on whole pixels at that size. The top bar uses that of 24 px, the SVG icon of the tab that of
16 px, sharp at 32 px too.
