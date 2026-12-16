<div align="center">

<img src="docs/icon.png" width="112" alt="The app's icon">

# Sharan Gallery

### Your photos, day by day.

A photo gallery for Sailfish OS.<br>
Part of [Sharan](https://github.com/bdancer/sharan).

<br>

<img src="docs/gallery.png" width="880" alt="Photos by day, one photo on the whole screen, and the albums">

<sub>The photos in these pictures are samples from Unsplash.</sub>

</div>

## What You Can Do

- **Find photos by day.** The last week has a heading for each day, older photos one for each month. Pinch to see one, three or five in a row. Photos on your memory card and in Android's photo folders are here too.
- **Look closely.** Swipe from photo to photo, double-tap or pinch to zoom, and pull down to go back. Swipe up for the details: camera, exposure, size and place, if the photo has them.
- **Turn the phone.** The photos turn with it, to either side, and use the whole width. The phone's own rotation lock counts here too.
- **Watch videos.** Play, pause, move through the video, or turn a wide one to fill the screen.
- **Keep albums.** Camera, Videos and Screenshots fill themselves, and Favorites holds what you mark with the heart. Make your own as well: an album is only a list, so your photos stay where they are.
- **Choose many at once.** Hold a photo and slide your finger over the others. Then share them, add them to Favorites or an album, or delete them.
- **Get deleted photos back.** A deleted photo goes to Recently Deleted, at the end of Albums, and stays there for 30 days. Recover brings it back to where it was.
- **Edit photos.** Crop, straighten, turn and mirror; set light, contrast, highlights, shadows, color, warmth, tint and vignette, or let Auto do it; or choose a filter: Vivid, Warm, Cool, Fade, Mono or Noir, as strong as you like. Undo and Redo go back and forth, and Hold to Compare shows the original. Your photo itself is never changed: Reset brings it back as it was, also months later.
- **Share.** Share opens the phone's share menu. An edited photo is shared as you see it. Save as Copy, in the details of an edited photo, writes it as a new photo beside the original, for other apps and your computer.

**How editing works.** An edit is a few lines of text in `~/.local/share/gallery/edits`, beside your favorites and albums: crop, angle, light, color. Every picture of the photo is drawn with it. A photo that another app renames keeps its edit, and so does a deleted one in Recently Deleted. Other apps, and the photo copied to a computer, show the original, until you choose Save as Copy.

**How deleting works.** Delete moves the file into a hidden folder named `.recently-deleted` beside it, on the same storage, so it still takes its room there. The Gallery removes it for good 30 days later, the next time it is opened. Delete Now in Recently Deleted removes it at once, after a question, and frees the room. Deleting ten photos or more at once asks first. Photos you delete in Sharan Camera go the same way.

The app uses the colors of your Sharan theme and changes along with it. Without Sharan it uses Tokyo Night, a dark blue theme. A photo or video you open always has a black background.

## Install

Download the package from [sailfish.bnblab.io](https://sailfish.bnblab.io/). [The install page](https://sailfish.bnblab.io/install.html) shows every step, also for getting updates.

The app runs in Sailfish OS's sandbox. At the first start the phone asks you to allow your pictures and videos, sound, and memory cards. The app also reads how the phone is held, to turn with it. Everything else on the phone stays closed to it.

Removing the app leaves its small copies of your photos in `~/.cache/gallery`, and your favorites, albums and edits in `~/.local/share/gallery`. Delete these two folders by hand if you don't want them any more. Photos in Recently Deleted stay in their `.recently-deleted` folders: recover or delete them in the app first.

Tested on the Jolla Phone (2026) with Sailfish OS 5.2 only, so other phones may have problems.

## Not There Yet

- HEIC photos are listed, but shown without a picture. GIFs do not move.
- No search, no map and no slideshow. A place is shown as plain coordinates.
- Albums cannot be renamed, and only an empty album can be removed.
- Videos can be watched, but not edited. The editor has no blur, markup, perspective, sharpening or healing yet, and edits cannot be copied from one photo to others.
- Other apps cannot open a photo in it.
- English only.

## Build

You need [Rust](https://rustup.rs) with the phone's target, and [uv](https://docs.astral.sh/uv/), which fetches the rest of the tools. The folder of [Sharan](https://github.com/bdancer/sharan) must lie beside this one, as `../sharan`: the photo viewer and the drawing are shared.

    rustup target add aarch64-unknown-linux-gnu
    uv run ../sharan/shared/check.py build --release

To install your own build, create the folder `/home/defaultuser/gallery` on the phone, copy two files, and make the first one executable:

| From | To |
|---|---|
| `target/aarch64-unknown-linux-gnu/release/gallery` | `/home/defaultuser/gallery/gallery` |
| `install/gallery.desktop` | `/home/defaultuser/.local/share/applications/gallery.desktop` |

`uv run tools/phone.py` tries Recently Deleted on a phone that `ssh jolla` reaches: it copies the program and made-up pictures into a new folder under `~/gallery-test` and counts the files after deleting and recovering. Your own photos are not touched.

Only the package runs in the sandbox, your own build doesn't. On Sharan's home screen the app then takes the place of the original Gallery.

What [Sharan Camera](https://github.com/bdancer/sharan_camera) needs too lies in Sharan's folder `shared`: `viewer` shows a photo or video, `library` finds and reads them, and `ui` draws the window, the text and the theme.

It is an independent project, not made or supported by the maker of Sailfish OS.

Sharan Gallery is under the [MIT License](LICENSE). The font is Inter, under the [SIL Open Font License](https://github.com/bdancer/sharan/blob/main/shared/ui/assets/LICENSE-Inter.txt). The icons are from Tabler, under the [MIT License](https://github.com/bdancer/sharan/blob/main/shared/ui/assets/LICENSE-Tabler.txt).
