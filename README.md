<p>
  <h1 align="center">Discord Quest Completer</h1>
</p>

A Windows desktop application for Discord Rich Presence and completing Discord Quest for games without needing to install the full actual games/applications. Perfect for completing Discord Quests and showing off your gaming status without the storage burden.

https://github.com/user-attachments/assets/de904123-07df-41a9-8db1-ff05cc7ccc9b

---

## 📥 Installation

### Windows

Go to the [Releases](https://github.com/meowinthishoe/discord-quest-completer/releases/latest) page and download one of these:

- **`discord-quest-completer-setup-<version>.exe`**: installs the app and adds it to the Start menu. It doesn't need administrator rights.
- **`discord-quest-completer-win32-x64-<version>.zip`**: runs without installing. Extract it and open `discord-quest-completer.exe`.

Windows may warn about an unknown publisher, because the app isn't signed. Click "More info" and then "Run anyway" to open it.

Alternatively, you can follow the [development setup instructions](#-development-setup) to build the app from source.

> [!IMPORTANT]
> Make sure you place or extract in a location where you have write or execute permissions.
> 
> The reason for this is that the app will create dummy game file in the same directory.
> By default, the app will not need to be run as administrator, unless if it was installed in a directory that requires elevated permissions. (e.g. `C:\Program Files\`, root of `C:\`, etc.)

> [!NOTE]
> Webview2 is required to run the app. WebView2 comes preinstalled on Windows 11. On versions older than Windows 11 you may need to install it manually.
> If you don't have it installed, you can download it from [here](https://developer.microsoft.com/en-us/microsoft-edge/webview2).

## Uninstall

If you used the setup, remove the app under "Installed apps" in the Windows settings.

If you used the zip, simply go to the folder where you extracted or placed the app and delete it's folder and thats it.

The content of the folder may look like this:

```text
discord-quest-completer/
├── discord-quest-completer.exe (main app)
├── data/ 
│   ├── src-win.exe (runner dummy template)
├── games/
│    ├── <game-id>/
```

---

## ✨ Features

- Simulate playing verified Discord games without installing a full game!
- Complete Discord Quests requiring 15-minute gameplay (not yet tested for Stream the game Quests)
- Only Discord Verified games are supported. The application fetches a list of games that Discord can automatically detect.
- Add your own executable path to a game. Discord no longer lists one for most newer games, so you can enter it yourself.
- Works with several Discord clients at once, such as the normal one and Canary. Each of them looks for running games by itself, so pressing "Play" once is enough.
- Counts down after you press "Play" and tells you, with a sound and a flashing taskbar button, when about 15 minutes are up. It goes by time only and can't see your quest progress in Discord.
- Run a program of your choice instead of the built-in window. It is copied to the folder and file name the game needs, and the original isn't changed.

### Games without an executable

1. Search for the game and add it to your list.
2. Select it and enter the path under "Add an executable path", for example `Game Folder/Binaries/Win64/game.exe`. A full path such as `C:\Games\...` works too.
3. Press "Play". Paths you add are kept when you restart the app.

### Updating the app

Open "Settings" and press "Check for updates". On Windows the app downloads the new version, replaces its own files and restarts. Your `games/` folder and settings are kept. After the update, the app shows what changed.

If the repository is private, you need to save a GitHub token there first. Create a [fine-grained token](https://github.com/settings/personal-access-tokens/new) that can only access this repository, with **Contents: Read-only** as its only permission. It is kept in the Windows Credential Manager and only sent to GitHub.

To publish an update, raise the version in `package.json` and `src-tauri/Cargo.toml`, add a section for it to `CHANGELOG.md` and merge it into `main`. The "publish" workflow then builds the app and publishes a release tagged `v<version>`. Merges that leave the version as it is publish nothing.

### Choosing the folder

"When I press Play" decides what happens to the folder Discord looks for:

- **Create a new folder**: the app creates it inside its own `games/` folder.
- **Rename a folder I choose**: the app renames your folder to the name the game needs and puts the program in it. It shows the old and new name and asks you first, and never renames over another folder.
- **Tell me how to do it myself**: the app only shows the folder and file name to use. Click them to copy.

### Using your own program

Press "Choose program" and pick an `.exe`. This replaces renaming and moving files by hand. Only that one file is copied, so choose a program that runs without other files next to it, and one that stays open.

## ⚙️ How It Works

This app creates small executable files that mimic the actual game processes that Discord looks for when detecting a verified game to use it for it's Rich Presence activity.
When launched/played, the tiny executables trigger Discord's Rich Presence/Registed Games detection. Discord checks if Game exe name is running, sometimes it needs to be a folder where the game is supposed to be, thats how mainly it detects the Games, we can clearly see this on the "Registered Games" in the settings.

The dummy game executale files used by this program are placed in a folder called  `games/` folder relative to the main application's exe.

> [!TIP]
> After launching some games over a period of time, those files may accumulate. For a little maintenance, you can manually delete the created folders under the `games/` folder if you need to.

## Use Cases

- Complete Discord Quests without downloading massive game files
- Show-off playing the latest games on your status if you want to. (Even if you don't really have it.)
- Save disk space while still participating in Discord's Quest.
- I want to complete the Quest but I don't want to install the game's anti-cheat, game is too big, or it won't run on my PC.
- Useful for users with limited internet bandwidth or storage space

---

## 🖥️ Supported Platforms

- Windows 11 (not tested on Windows 10 but it should work)

### 🐧 Linux and 🍎 MacOS Support?

_TL;DR: Linux and macOS are experimental. Only Windows has pre-built releases._

There are dummy game runners for Linux (`src-linux`, needs GTK 4) and macOS (`src-darwin`), but you have to build the app from source to use them. Whether Discord detects the dummy game on these platforms isn't guaranteed.

---

## 🛠️ Tech Stack

- 🦀 Rust
- 🌐 Vue.js
- 🧰 Tauri

## 🧑‍💻 Development Setup

### 🖥️ Recommended IDE Setup

- [VS Code](https://code.visualstudio.com/) + [Volar](https://marketplace.visualstudio.com/items?itemName=Vue.volar) + [Tauri](https://marketplace.visualstudio.com/items?itemName=tauri-apps.tauri-vscode) + [rust-analyzer](https://marketplace.visualstudio.com/items?itemName=rust-lang.rust-analyzer)

### 📋 Requirements

- Tauri - make sure the [pre-requisites](https://tauri.app/start/prerequisites/) are installed such as Rust.
- NodeJS - use any that is latest or node 20+
- pnpm - project uses pnpm as package manager for the frontend.

### 🛠️ Development

Install dependencies for the Vue.js frontend using pnpm

```bash
pnpm install
```

Build the dummy game binary for your platform and copy it to the tauri application's "resources" folder.

```bash
pnpm sync:runner
```

Then run the Tauri dev command to start the development server.

```bash
pnpm tauri dev
```

To refresh the bundled list of detectable games (`src/assets/gamelist.json`) from the Discord API:

```bash
pnpm update:gamelist
```

---

## Other Thoughts

### The Discord's RPC server and Rich Presence 

There is also an experimental action like Discord RPC functionality along the selected game.
It connects to Discord's RPC Gateway to send Activity updates for the selected game using its App ID, even if the game is not actually running. (This is Rich Presence only so Quests will not detect it)

Though this is functional as it uses Discord Rich Presence, what happens is it uses the App ID of some App on Discord and connects it to the RPC.  
See: [Discord Developer Docs – Creating an App](https://discord.com/developers/docs/quick-start/getting-started#step-1-creating-an-app)

For example, the App ID for Overwatch is `356875221078245376`, and we use it with something like [discordjs/rpc](https://github.com/discordjs/RPC).

```js
// Set this to your Client ID.
const clientId = '356875221078245376'; // This is Overwatch's App ID on Discord, not one I created.
DiscordRPC.register(clientId);

const rpc = new DiscordRPC.Client({ transport: 'ipc' });
const startTimestamp = new Date();

// You will see "Verified Overwatch" on Discord Activity with custom details.
rpc.setActivity({
  details: `Bleet bleet`,
  state: 'in bleet bleet party',
  startTimestamp,
});
```

This may not be the intended use of Discord's RPC and may violate their Terms of Service.  
I am not entirely sure if you can use others' App IDs other than the ones you own in the Discord Developer Dashboard for the application you are developing.
Use this feature at your own risk.

### Disclaimer

This tool is intended for educational purposes and personal use. Please respect Discord's terms of service, partners, game publishers and advertisers rights when using this application.

The creators and maintainers of this project are not liable for any damages, account suspensions, or other consequences that may arise from using this software. Use at your own risk.

Discord is a registered trademark of Discord Inc. It is referenced on this open-source project for descriptive and definition purposes only and does not imply any affiliation, sponsorship, or endorsement by Discord Inc in any way.

---

## Credits

Based on [discord-quest-completer](https://github.com/markterence/discord-quest-completer) by Mark Terence Tiglao. The app also reads the game list that the original project publishes.

## License

[MIT License](LICENSE) © Mark Terence Tiglao - 2025
