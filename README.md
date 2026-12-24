# Grumble

A grumpy little gremlin who lives on your screen.

![All the gremlins](docs/gremlins.gif)

He walks on your windows, climbs them, naps, and steals your mouse for a second. You can grab him, swing him around and throw him. He spins, bounces off the walls and rolls, then gets mad about it. If you rub the mouse on him, he secretly likes it.

## Feed him

Right click him and pick **Feed**. A snack falls down, and he runs or jumps to get it. Everyone has a favorite, and nobody likes broccoli (well, almost nobody).

He remembers you, even after a restart. Feed him and pet him, and he gets more hearts. With more hearts he says nicer things and steals your mouse less often. Throw him around and he likes you a bit less. You can see his tummy and hearts at the top of his menu.

## Two gremlins

Pick **Second gremlin** in the menu. It can be another one, or the same one twice. They argue, dance, play tag, shove each other and fight over snacks.

## Hats

Pick **Hat** in the menu: Santa hat, party hat, crown, top hat, wizard hat or propeller hat. It stays on his head in every move, even upside down. He will complain.

## Pictures

**Off until you say yes.** Turn it on with **Pictures > Let him bring pictures**, and now and then he walks off the screen and pushes a picture back in. Drag it around, close it with the X, or wait and it goes away.

He has his own drawings. With **Give him photos...** you can pick photos for him too. He makes small copies of only those, in his own folder on your PC, and never changes your real ones. **Take his photos away** deletes the copies. He brings nothing while you share your screen on Discord (if you let him notice that) or while a game is on.

## What he reacts to

- Typing very fast (he covers his ears)
- Games: he sits down with popcorn and watches. If he gets bored, he plays his own. He keeps his hands off your mouse until you stop
- Claude and other AIs: he tells you when they're working and when they're done ([how it works](docs/watch-ai.md))
- The time, and a few special days
- Discord calls, **only if you say yes**. He asks first, and you can turn it off any time with **Notice Discord calls** in his menu
- The kind of app you have open: music, videos, code, chat, art, browsers
- You leaving and coming back
- Late nights, early mornings, way too many windows
- Your battery: he panics when it's almost empty and calms down when you plug it in

**What he can see:** the program's name (like `spotify`), where windows are, where the mouse is, *when* something was pressed, and how hard AI programs are working. **What he never looks at:** which keys you press, window titles, your chats, your notifications, what's on your screen, or your files (except photos you pick for him). He has no internet code, so nothing is sent anywhere. The only things he saves are his own settings, your packs, what he remembers about you (how often you fed, petted and threw him, and when you met), and small copies of photos you give him. You can turn reactions off in his menu.

**Discord calls are off until you say yes.** Then he sees three more things: if Discord is using your microphone, how loud it is (just a number, like a volume meter), and if you share your screen. For that he looks for a helper inside Discord with the name `golive-thumbnail`, and at how busy Discord keeps the graphics card with making video (a camera can look the same). He doesn't see the video. He never hears, records or saves any sound, and he can't see who you talk to. On Linux he only sees that you are in a call.

## His menu

Right click him, or click his icon near the clock.

- **Behave** hides him. Click it again, or start Grumble again, to bring him back.
- **Gremlin** picks who lives on your screen: Migood, Grumble, Sticky, Burnt Toast or Wisp.
- **Drag my windows** lets him push, pull and ride your windows around. He waits until your hands are off the mouse and keyboard, never pushes a window off the screen, and leaves big (maximized) windows, games and screen shares alone. Click it to turn it off.
- You can also change his size, stop the mouse stealing, and start him with the PC.
- **Extra bouncy** makes him bounce for much longer.
- When a game is fullscreen, he jumps to your other monitor. With only one monitor, he hides.

## Make your own gremlin

It's a folder of pictures and a small text file. The easiest way is to draw over [Template Guy](docs/template-guy.zip), who comes with notes on every line. See [how to make a pack](docs/make-a-pack.md).

## Windows and Linux

- **Windows 10 and 11:** everything works. Windows may say the app is unknown, because it isn't signed.
- **Linux with X11:** everything works. You need a desktop that can show see-through windows (most can).
- **Android (new, still being tested):** he walks along the bottom of your phone over your other apps and climbs the sides. Tap him to pet him, hold him to pick him up, and feed him in his app. With the keyboard open he stands on top of it; Android only tells him how tall it is, never what you type. Hats and pictures work there too. He can't see your screen or other apps, so there's no window climbing, mouse stealing or reacting to apps. Android hides him on some screens, like Settings. The code is in `android/`.
- **Linux with Wayland:** he only walks along the bottom. Wayland doesn't let apps see other windows or move the mouse.

## Build it yourself

You need [Rust](https://rustup.rs), Node, and the [Tauri requirements](https://v2.tauri.app/start/prerequisites/).

```sh
npx @tauri-apps/cli@2 dev      # try it
npx @tauri-apps/cli@2 build    # make the installer
python3 tools/draw_packs.py packs   # draw the built-in gremlins again (needs Pillow)
```

- `src-tauri/src/brain.rs` is how he moves and feels
- `src-tauri/src/food.rs` is snacks and what he remembers
- `src-tauri/src/gift.rs` and `pictures.rs` are the pictures he brings
- `src-tauri/src/duo.rs` is what two gremlins do together
- `src-tauri/src/react.rs` is what he notices
- `src-tauri/src/platform/` is the Windows and Linux parts
- `ui/` only draws him

MIT license.
