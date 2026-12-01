# Logo «D&D Table Master»

`logo.png` was drawn for this project; it is not taken from any game or franchise.

The app icon in `app-icon.svg` and `app-icon.ico` adapts the project's original die mark for
use at small sizes. The vector source uses paths and polygons. The Windows icon includes
16, 20, 24, 32, 40, 48, 64, 128 and 256 px images.

Rebuild `app-icon.res` from `app-icon.rc` with the Windows SDK resource compiler after
changing the Windows icon. The game, portable launcher and setup link the compiled resource.

Fonts used for the letters, both under the SIL Open Font License 1.1
(<https://openfontlicense.org>):

- **New Rocker** by Pablo Impallari (the two big letters D) —
  <https://fonts.google.com/specimen/New+Rocker>
- **Cinzel** by Natanael Gama (the words TABLE MASTER and the ampersand) —
  <https://fonts.google.com/specimen/Cinzel>,
  <https://fonts.google.com/specimen/Cinzel+Decorative>

The picture is rebuilt by `tools/logo/` (SVG drawn by `gen.py`, rendered by `shot.js` with
Playwright). The fonts are not stored in the repository; `gen.py` reads them from
`../fonts`, downloaded from <https://github.com/google/fonts>.
