# 149 texture preview: RGBA, RGB and single channels
status: done
depends: 074

## goal
Asked for by the user (2026-12-22): a metallic + smoothness map keeps smoothness in alpha. Where that is 0 the preview is
only the checkerboard and hides the map's colours. Every texture stays drawn the same way; the large preview gets the
switch Unity has.

## scope
- in: `[ RGBA | RGB | R | G | B | A ]` at the top of the lightbox, RGBA each time it opens, the same for all textures
- in: the stored values, also under fully transparent pixels; a single channel as solid grey
- in: A disabled with a hint for a file without an alpha channel
- in: a switch decodes nothing again while the lightbox has the pixels, and converts off the UI thread
- out: thumbnails and the hover preview

## done when
- tests: an image with alpha 0 and different R, G and B gives the right pixels in each mode, also shrunk; a switch works
  without decoding again; RGBA on opening; A disabled without alpha
- UI test: the switch by mouse and keyboard, Escape closes, the switch inside the window down to 320 wide
- snapshots of RGBA, RGB, A and a narrow window looked at

## spec
`doc/ui/textures.md` "texture thumbnails"
