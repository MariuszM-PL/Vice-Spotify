<h1 align="center">
  <br>
  <img src="logo.png" alt="Vice-Spotify" width="200">
  <br>
  Vice-Spotify
  <br>
</h1>

<h4 align="center">Your Spotify as a real station in GTA VI's radio picker, with your playlists on the controller</h4>

<p align="center">
  <img src="docs/images/picker-song.png" alt="Spotify in GTA VI's radio picker, with the song and the artist" width="90%">
</p>

<p align="center">
  <img src="docs/images/launcher-main.png" alt="The Vice-Spotify launcher" width="49%">
  <img src="docs/images/launcher-setup.png" alt="First setup in the launcher" width="49%">
</p>

<p align="center">
  <a href="#features">Features</a> •
  <a href="#requirements">Requirements</a> •
  <a href="#install">Install</a> •
  <a href="#first-setup-in-the-launcher">Setup</a> •
  <a href="#using-it">Using it</a> •
  <a href="#settings">Settings</a> •
  <a href="#troubleshooting">Troubleshooting</a> •
  <a href="#what-it-touches">What it touches</a> •
  <a href="#building-from-source">Building</a> •
  <a href="#credits">Credits</a>
</p>

Vice-Spotify is a fork of [GTA VI Spotify Radio](https://github.com/c4k3ss/GTA-VI-Spotify-Radio) by c4k3ss. It keeps
what the original does: a **Spotify** station in the radio picker, played through the game's own car audio. It adds a small
**launcher** (`Vice-Spotify.exe`) where you log in to Spotify once, pick the playlists your controller switches
between, set the options, and start the game.

> The launcher speaks **English and Polish** (the **PL/EN** button in its corner).

## Quick start

1. **Download** `vice_spotify.asi` and `Vice-Spotify.exe` from [Releases](../../releases).
2. **Copy both** into larp's `mods` folder (next to `larp.exe`; create `mods` if it isn't there).
3. **Open `Vice-Spotify.exe`.** It shows six numbered steps; follow them:
   1. Click **Open Spotify for Developers** and log in with your Spotify account.
   2. Click **Create app**. Name and description: anything, e.g. *Vice-Spotify*.
   3. In **Redirect URIs** paste the address the launcher shows (its **Copy** button copies it) and click **Add**.
   4. Tick **Web API**, tick the terms checkbox, click **Save**.
   5. Click **Settings** (top right), copy the **Client ID**, and click **📋 Paste** in the launcher. A green
      **✓ Looks right** means it's the right one.
   6. Click **Log in with Spotify** and press **Agree** in the browser. Your playlists appear in the launcher.
4. **Pick the game's start file** once: **📂 Browse…** next to *The game's start file*, then `larp.exe` (or the
   `.cmd` you start the game with).
5. Click **▶ Play**. In the game, get in a car, hold **d-pad left** to open the radio picker and move to **Spotify** with **LB** / **RB**.

That's all. Next time: open the launcher and click **Play**, or start the game the way you always do.

## Features

* **A station in the radio picker**: "Spotify", with its own icon, next to the game's stations.
* **Through the game's audio**: Spotify plays from the car's speakers like any station, with the game's radio volume
  and the car's sound. While you listen, Spotify on your PC is silenced so you only hear it in the game.
* **Your playlists on the controller**: hold d-pad left (the radio picker) and press **Y** for the next playlist. Its
  name shows in the picker for a few seconds. **B** / **X** skip songs, **RT** / **LT** set the station's volume.
* **Launcher**: one window before the game for the Spotify login, the playlists for **Y** (in your order, or all of
  them), shuffle, volume and options, and a big **Play** button.
* **Spotify in the background**: the Spotify app starts hidden with the game and is paused and closed when the game
  ends (even after a crash).
* **Follows the radio**: tune to it and Spotify plays, tune away or leave the car and it pauses.
* **Song and artists in the picker**: the title and the artists of what's playing, live.
* **As loud as the game's stations**: your music is matched to the game's loudness. Local files are measured and
  turned down to the same level.
* **Album cover (optional)**: the station's icon can show the cover of the song.
* **Dances to the beat**: your character's in-car dance follows the real tempo of the song.
* **Any game language**: the station is found whatever language the game is set to.

## Requirements

* GTA VI, the Xbox Series build **1.0.2.1**, running on PC under **[larp](https://github.com/larpcity/larp)**. Other
  runtimes for that build may work through an .asi loader (untested). On any other game build the mod logs it and
  changes nothing.
* **Windows 10 or 11** with the **WebView2 runtime** (built into Windows 11 and current Windows 10) for the launcher.
  Capturing one app's audio needs a recent Windows; Windows 10 is untested.
* The **Spotify desktop app**, installed and signed in on the same PC as the game (not the web player). You don't
  have to open it: the mod starts it hidden with the game and closes it when the game ends.
* **For the playlists (Y): Spotify Premium** and a free **Spotify developer app** of your own (two minutes, once; the
  launcher walks you through it). Spotify only lets apps start playback on Premium accounts. Without them the station
  still works: B / X skip and you choose music in the Spotify app itself.

## Install

1. Download `vice_spotify.asi` and `Vice-Spotify.exe` from [Releases](../../releases), or
   [build them](#building-from-source).
2. Close the game.
3. Copy **both** into the folder your runtime loads mods from:
   * **larp**: the `mods` folder next to `larp.exe` (create it if it isn't there).
   * **Other runtimes** (untested): an .asi loader such as [VISE](https://github.com/letilav0/VISE) (its `plugins\`
     folder) or [ViceASI](https://github.com/PEVsufferer/ViceASI).
4. Open `Vice-Spotify.exe`, do the [first setup](#first-setup-in-the-launcher), and press **Play**.

**"Windows protected your PC"?** The first time you open `Vice-Spotify.exe`, Windows SmartScreen may show this,
because the program isn't signed with a paid certificate. Click **More info**, then **Run anyway**. The release files
are built by GitHub from the code in this repository (see the release's *Actions* run and `SHA256SUMS.txt`), so you
can check exactly what you run.

If you had the original GTA VI Spotify Radio installed, remove its `vi_radio.asi` / `vi_radio.dll` first: only one of
them can run the station. Vice-Spotify takes over its settings and Spotify login files (`vi_radio_*`) the first time it
runs and renames them to `vice_spotify_*`.

## First setup in the launcher

You do this once. The playlists need your own Spotify developer app: an app in Spotify's *development mode* only
works for accounts its owner added, and a shared one would hit Spotify's request limits. With your own app, both are
yours alone.

1. In the launcher, click the **developer.spotify.com/dashboard** link and log in with your Spotify account.
2. Click **Create app**. Name and description can be anything (for example *Vice-Spotify*).
3. Under **Redirect URIs** add exactly (the launcher has a **Copy** button for it):
   ```
   http://127.0.0.1:8787/callback
   ```
4. Under **Which API/SDKs are you planning to use?** tick **Web API**, accept the terms and click **Save**.
5. Open the app's **Settings**, copy the **Client ID** (32 letters and digits) and click **📋 Paste** in the
   launcher (or paste it into the field yourself). The launcher picks the ID out of whatever you copied and shows
   **✓ Looks right**. You don't need the Client Secret: the launcher logs in with PKCE, the method meant for apps
   without a secret.
6. Click **Log in with Spotify**. Your browser opens Spotify's own login page; accept, and the launcher shows your
   name and your playlists.

The login is kept in `vice_spotify_token.json`, so next time the launcher (and the mod in the game) are ready right
away. You never paste a token or a password anywhere.

## Using it

* **Start the game from the launcher** (**Play**), or the way you always do: the mod reads the launcher's settings
  either way. Set the game's start file once in the launcher (**Browse…**): `larp.exe` or the `.cmd` you play with.
* **Hear it in the game**: tune the car radio to **Spotify**. Spotify on the PC goes quiet and the music comes from
  the car. Leave the station and Spotify pauses after a moment; come back and it resumes.
<p align="center">
  <img src="docs/images/picker-playlist.png" alt="Y: the next playlist's name and number in the picker" width="49%">
  <img src="docs/images/picker-volume.png" alt="RT / LT: the station's volume in the picker" width="49%">
</p>

* **Next playlist**: hold d-pad left + **Y**. The playlist's name and its number (e.g. *Playlist 2/5*) show in the
  picker for a few seconds. Which playlists: click them in the launcher (the pink numbers are the order); with none
  picked, Y goes through Liked Songs and all your playlists. **Shuffle** in the launcher shuffles them.
* **Skip**: hold d-pad left + **B** (next) / **X** (previous), or your keyboard's media keys.
* **Volume**: the launcher's slider sets the station's volume in the game (0–150%), or hold d-pad left + **RT** /
  **LT** for 10% up / down (shown in the picker for 2 s).
* The controller buttons only count while the game window has focus and the car radio plays the station.

The sound always comes from the Spotify app on the PC, which the mod starts hidden in the background. To see its
window, open Spotify as usual.

## Settings

The launcher's options are saved in `vice_spotify.json` next to the mod:

| Option | Default | What it does |
|---|---|---|
| Start Spotify (hidden) with the game | on | Off: the mod doesn't start the Spotify app. |
| Close Spotify when the game ends | on | Off: Spotify is only paused when the game ends. |
| Controller buttons | on | Off: d-pad left + B / X / Y / RT / LT do nothing. |
| Album cover as the station's icon | off | The station's icon shows the cover of the song. |
| Pause a Spotify already playing when the game loads | on | Off: Spotify keeps playing as the game world loads. |

Advanced, in an optional text file **`vice_spotify.toml`** next to the mod (one per line):

| Setting | Default | What it does |
|---|---|---|
| `normalize_local_files = false` | true | Don't turn loud local files down. |
| `local_files_lufs = -11` | -14 | Loudness target for local files (-11 matches Spotify's *Loud*, -19 *Quiet*). |

Keep Spotify's **Normalize volume** on (Settings > Playback, level *Normal*): streamed songs then come out as loud as
the game's stations.

**Your own icon:** an optional `icon_rgba.bin` next to the mod replaces the built-in Spotify icon. With Python and
Pillow: `python tools/make_icon.py picture.png icon_rgba.bin`.

**Updates:** this fork doesn't update itself. Download new versions from Releases.

**Uninstall:** delete `vice_spotify.asi`, `Vice-Spotify.exe`, the `Vice-Spotify.exe.WebView2` folder and the
`vice_spotify*` files next to them. To also revoke the app's access, remove it at
[spotify.com/account/apps](https://www.spotify.com/account/apps/) or delete it in the developer dashboard.

## Troubleshooting

Everything the mod does is written to **`vice_spotify.log`** next to it. Look there first.

| Problem | What to do |
|---|---|
| No Spotify station in the radio picker | Check `vice_spotify.log`: it says whether your game build is supported. The mod has to be in the right `mods` folder. |
| The station is there but silent | The Spotify desktop app must be running and playing. Its sound is taken from the app itself, not your speakers. |
| Music plays from the PC, not the car | The car radio isn't on the Spotify station yet. Spotify is only silenced while the station plays. |
| Spotify stays silent on the PC after the game | It is restored on exit; after a crash, the next start puts it back. Or raise Spotify in the Windows volume mixer. |
| Spotify login says *INVALID_CLIENT: Invalid redirect URI* | The redirect URI in your Spotify app must be exactly `http://127.0.0.1:8787/callback` (`127.0.0.1`, not `localhost`). |
| The login doesn't come back to the launcher | Another program uses port 8787, or a firewall blocks `127.0.0.1`. Close it and try again. |
| Y shows a playlist but it doesn't start | Starting playback from apps needs Spotify Premium. The mod starts Spotify itself and waits up to 30 s; if it still fails, open Spotify, check you're logged in, and play anything once. |
| B / X / Y / RT / LT do nothing | Click into the game window (it needs focus) and tune the car radio to Spotify. Check the option *Controller buttons* in the launcher. |
| The launcher's window stays empty | Install the [WebView2 runtime](https://developer.microsoft.com/microsoft-edge/webview2/). |

## What it touches

* **The running game's memory**, while it runs: a copy of a station for the radio picker, its name and icon, the song text,
  the dance, and the audio of that one station. No game file is changed.
* **Spotify's volume and mute in the Windows mixer**: while the station plays, Spotify's own output is turned down
  to -80 dB and unmuted, so you only hear it through the game. It's put back when you tune away or close the game
  (the old volume is kept in `vice_spotify_volume.txt` in case of a crash).
* **The Spotify app**: started hidden with the game (if it isn't running), paused and closed when the game ends. A
  small helper process (`rundll32`) waits for the game to end to do that.
* **Spotify's playback**, through Windows' media controls (the ones your media keys use): play, pause, skip. Song
  title and artists are read from those controls and from Spotify's window (read-only).
* **Spotify's audio**, captured from the Spotify process only (not your other apps or the microphone).
* **Your controller**, read-only, through XInput: to see d-pad left + B / X / Y / RT / LT.
* **Your local files**, read-only: Spotify's list of them is read, and each file is measured once for loudness.
* **The network**: only Spotify's own servers (`accounts.spotify.com`, `api.spotify.com`), with **your** Client ID,
  to log in, list your playlists and start one. The launcher listens on `127.0.0.1:8787` (this PC only) for the few
  seconds of the login. Nothing else is contacted and nothing is sent anywhere else.
* **Files next to the mod**: `vice_spotify.log`, `vice_spotify.json` (options, volume, playlists for Y),
  `vice_spotify_token.json` (your Client ID and Spotify login: keep it private), `vice_spotify_state.json`,
  `vice_spotify_volume.txt`, `vice_spotify_loudness.txt`, and the launcher's `Vice-Spotify.exe.WebView2` folder.

## How it works

* **The station** is a copy of one of the game's stations, made at start-up and added to the radio picker with its own name
  and icon.
* **The audio:** the game still streams one of its own songs for the copy (the "carrier"). The mod hooks the game's
  wave player, and each mixer tick it overwrites the carrier's decoded audio with Spotify's, captured from the Spotify
  process. Everything after that is the game's own mixing: car, distance, volume, effects.
* **The loudness:** the carrier's headroom is undone so your music plays at the same -14 LUFS as the game's songs.
* **Song text:** the picker's title and artist lookups for this station are answered with the current song.
* **The icon** is a texture of the mod's, put in the slot of an unused station's icon. If the game's texture
  streaming takes it over, the mod makes it again.
* **The playlists:** the Spotify Web API (OAuth with PKCE, your own Client ID) lists them and starts them, always on
  the Spotify app of this PC. The launcher is a native window whose inside is drawn by WebView2.

## Building from source

Needs Rust (MSVC toolchain) through rustup. The `rust-toolchain.toml` files pin the compiler version.

```
cd asi
cargo build --release
cd ../launcher
cargo build --release
```

The results are `asi/target/release/vice_spotify.dll` (rename it to `vice_spotify.asi`) and
`launcher/target/release/Vice-Spotify.exe`. Tests: `cargo test --release --lib` in `asi`.

## Credits

* **[GTA VI Spotify Radio](https://github.com/c4k3ss/GTA-VI-Spotify-Radio)** by c4k3ss: the original mod this fork
  is built on (the station, audio, song text, icon, dance and controller skip).
* **[VI-Patch](https://github.com/ZiZc3/VI-Patch)** (PS5): the custom radio's wave player method.
* **[larp](https://github.com/larpcity/larp)**: runs the game on PC and loads the `mods` folder.

## License

[MIT](LICENSE), like the original. Not affiliated with Rockstar Games, Take-Two Interactive or Spotify. Contains no
game files or game code. Spotify is a trademark of Spotify AB.
