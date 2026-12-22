# Grumble

A grumpy little gremlin who lives on your screen.

![All the gremlins](docs/gremlins.gif)

He walks on your windows, climbs them, naps, and steals your mouse for a second. You can grab him and throw him. He gets mad about it. If you rub the mouse on him, he secretly likes it.

## What he reacts to

- Typing very fast (he covers his ears)
- The kind of app you have open: games, music, videos, code, chat, art, browsers
- You leaving and coming back
- Late nights, early mornings, low battery, way too many windows

**What he can see:** the program's name (like `spotify`), where windows are, where the mouse is, and *when* something was pressed. **What he never looks at:** which keys you press, window titles, what's on your screen, or your files. He has no internet code, so nothing is sent anywhere. The only things he saves are his own settings and packs. You can turn reactions off in his menu.

## His menu

Right click him, or click his icon near the clock.

- **Behave** hides him. Click it again, or start Grumble again, to bring him back.
- **Gremlin** picks who lives on your screen: Migood, Grumble, Sticky, Burnt Toast or Wisp.
- You can also change his size, stop the mouse stealing, and start him with the PC.
- He hides by himself when a game is fullscreen.

## Make your own gremlin

It's a folder of pictures and a small text file. See [how to make a pack](docs/make-a-pack.md).

## Windows and Linux

- **Windows 10 and 11:** everything works. Windows may say the app is unknown, because it isn't signed.
- **Linux with X11:** everything works. You need a desktop that can show see-through windows (most can).
- **Linux with Wayland:** he only walks along the bottom. Wayland doesn't let apps see other windows or move the mouse.

## Build it yourself

You need [Rust](https://rustup.rs), Node, and the [Tauri requirements](https://v2.tauri.app/start/prerequisites/).

```sh
npx @tauri-apps/cli@2 dev      # try it
npx @tauri-apps/cli@2 build    # make the installer
python3 tools/draw_packs.py packs   # draw the built-in gremlins again (needs Pillow)
```

- `src-tauri/src/brain.rs` is how he moves and feels
- `src-tauri/src/react.rs` is what he notices
- `src-tauri/src/platform/` is the Windows and Linux parts
- `ui/` only draws him

MIT license.
