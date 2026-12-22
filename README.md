# Grumble

A grumpy little gremlin who lives on your screen.

![All the gremlins](docs/gremlins.gif)

He walks on your windows, climbs them, naps, and steals your mouse for a second. You can grab him, swing him around and throw him. He spins, bounces off the walls and rolls, then gets mad about it. If you rub the mouse on him, he secretly likes it.

## What he reacts to

- Typing very fast (he covers his ears)
- Games: he sits down with popcorn and watches. If he gets bored, he plays his own
- Claude and other AIs: he tells you when they're working and when they're done ([how it works](docs/watch-ai.md))
- The time, and a few special days
- Discord calls, **only if you say yes**. He asks first, and you can turn it off any time with **Notice Discord calls** in his menu
- The kind of app you have open: music, videos, code, chat, art, browsers
- You leaving and coming back
- Late nights, early mornings, low battery, way too many windows

**What he can see:** the program's name (like `spotify`), where windows are, where the mouse is, *when* something was pressed, and how hard AI programs are working. **What he never looks at:** which keys you press, window titles, your chats, your notifications, what's on your screen, or your files. He has no internet code, so nothing is sent anywhere. The only things he saves are his own settings and packs. You can turn reactions off in his menu.

**Discord calls are off until you say yes.** Then he sees three more things: if Discord is using your microphone, how loud it is (just a number, like a volume meter), and if Discord is making video, which usually means you share your screen or your camera is on. He never hears, records or saves any sound, and he can't see who you talk to. On Linux he only sees that you are in a call.

## His menu

Right click him, or click his icon near the clock.

- **Behave** hides him. Click it again, or start Grumble again, to bring him back.
- **Gremlin** picks who lives on your screen: Migood, Grumble, Sticky, Burnt Toast or Wisp.
- You can also change his size, stop the mouse stealing, and start him with the PC.
- **Extra bouncy** makes him bounce for much longer.
- When a game is fullscreen, he jumps to your other monitor. With only one monitor, he hides.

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
