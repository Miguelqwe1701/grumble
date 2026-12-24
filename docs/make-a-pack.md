# Make your own gremlin

A gremlin pack is a folder with pictures and one small text file. No coding needed.

**The easy way:** start with [Template Guy](template-guy.zip). He is a plain guy with every move, and his `pack.toml` has notes that explain every line. He is also in the folder that **Gremlin > Add your own...** opens. Right click the zip, pick **Extract All**, then pick him in the menu and start drawing over his pictures.

**From nothing:**

1. Click Grumble's icon near the clock, then **Gremlin > Add your own...**. A folder opens.
2. Make a new folder in there, like `my-cat`.
3. Put your pictures in it, plus a file called `pack.toml`.
4. Open the menu again (pick any gremlin to refresh the list) and choose yours.

## The pictures

- PNG files with a see-through background. All the same size, and square. 256 x 256 is best.
- He must face **right**. The app flips him when he goes left.
- Name them after the move and the frame: `walk_1.png`, `walk_2.png`, `walk_3.png`...

## pack.toml

```toml
name = "My Cat"
author = "You"
size = 256      # every picture is this many pixels wide and tall
feet = 238      # how far down his feet are, in pixels
wall = 190      # where his hands touch a wall when he climbs (you can leave this out)
hand = [160, 150]    # where his hand is when he eats (you can leave this out)
favorite = "cookie"  # or pizza, noodles, strawberry, broccoli
hat_size = 84        # how wide a hat is on his head (you can leave this out)

[moves.idle]
frames = 4      # how many pictures
fps = 6         # pictures per second
hat = [[128, 40, 0]]    # where a hat sits (you can leave this out, see below)

[moves.walk]
frames = 8
fps = 12

[moves.land]
frames = 4
fps = 8
loop = false    # play once, then stop on the last picture

[says]          # you can leave this out too
hello = ["Meow.", "Feed me."]
held = ["Put me down!"]
```

## Hats

`hat` is where the middle of the hat's brim goes: `[from the left, from the top, tilt]`, in pixels, and the tilt in degrees. Write one for every picture of a move, or just one if his head stays still. In a move without `hat`, he wears no hat.

## Moves

Only `idle` and `walk` are needed. If one is missing, he uses the closest one you have.

`idle` `walk` `climb` `nap` `fall` `tumble` `land` `held` `steal` `bored` `sleepy` `angry` `happy` `sit` `dance` `cover` `watch` `game` `laptop` `juggle` `eat`

(`tumble` is for flying after a throw. Draw him upright, the app spins him. `cover` is for covering his ears when you type fast. `watch` is for watching you play, and `game` is him playing. For `eat`, leave his hand empty: the app puts the snack there.)

## Things he can say

`hello` `idle` `bored` `sleepy` `angry` `happy` `nap` `wake` `held` `thrown` `land` `shaken` `climb` `steal` `pet` `typing` `browser` `code` `game` `music` `video` `chat` `art` `back` `late` `morning` `battery` `windows` `bounce` `hop` `watching` `playing` `time` `hour` `ai` `ai_start` `ai_busy` `ai_done` `ai_asks` `christmas` `newyear` `halloween` `call_start` `call_end` `share_start` `share_end` `sharing` `chatty` `silent` `loud` `ask_discord` `yes` `no` `drag` `stuck` `hat` `hat_off` `battery_empty` `charging` `battery_full`

Food and friends: `hungry` `yum` `favorite` `yuck` `full` `stuffed` `too_far` `lost_snack` `friend` `hello_friend` `missed` `memory` `meet` `argue` `argue_back` `together` `tag` `shove` `shoved`

Pictures: `fetch` `gift` and `note` (the words on his drawings)

You can write `{time}` in a line, and he says the real time there. `{meals}`, `{pets}`, `{throws}` and `{days}` turn into how often you did that, and for how many days he knows you. Popular games can have their own lines too: `roblox` `minecraft` `fortnite` `valorant` `geometrydash` `terraria`

If something is wrong with your pack, he tells you what to fix.
