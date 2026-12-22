# Let him watch your AI

He can tell you when Claude or another AI starts working, finishes, or wants an answer.

## Without any setup: he guesses

He looks at how hard AI programs on your PC are working (Claude, ChatGPT, Codex, Ollama, LM Studio and a few more). Busy for a while means it's working. Quiet again means it's done.

It's only a guess, so he can be wrong. He can't tell when an AI works on a website or in the cloud, because then your PC isn't doing the work. He never reads your chats or your notifications.

## With a small setup: he knows for sure

Any program can tell him by running one of these:

```
Grumble --ai start
Grumble --ai done
Grumble --ai ask
```

If Grumble isn't running, nothing happens.

**Claude Code** can do this by itself. Open `C:\Users\YOU\.claude\settings.json` and add this. Change the path to where your Grumble is. If you already have a `"hooks"` part, add these inside it.

```json
{
  "hooks": {
    "UserPromptSubmit": [{ "hooks": [{ "type": "command", "async": true, "command": "C:/Path/To/Grumble.exe", "args": ["--ai", "start"] }] }],
    "Stop": [{ "hooks": [{ "type": "command", "async": true, "command": "C:/Path/To/Grumble.exe", "args": ["--ai", "done"] }] }],
    "Notification": [{ "matcher": "permission_prompt", "hooks": [{ "type": "command", "async": true, "command": "C:/Path/To/Grumble.exe", "args": ["--ai", "ask"] }] }]
  }
}
```

Once something tells him like this, he stops guessing until you restart him. You can turn all of it off with **Watch my AI** in his menu.
