<h1 align="center">
  <br>
  <img src="logo.png" alt="Vice-Spotify" width="200">
  <br>
  Vice-Spotify
  <br>
</h1>

<h4 align="center">Your Spotify as a real station on GTA VI's radio wheel, with your playlists on your phone</h4>

<p align="center">
  <a href="#features">Features</a> •
  <a href="#requirements">Requirements</a> •
  <a href="#install">Install</a> •
  <a href="#set-up-the-phone-panel">Phone panel</a> •
  <a href="#using-it">Using it</a> •
  <a href="#settings">Settings</a> •
  <a href="#troubleshooting">Troubleshooting</a> •
  <a href="#what-it-touches">What it touches</a> •
  <a href="#building-from-source">Building</a> •
  <a href="#credits">Credits</a>
</p>

Vice-Spotify is a fork of [GTA VI Spotify Radio](https://github.com/c4k3ss/GTA-VI-Spotify-Radio) by c4k3ss. It keeps
everything the original does: a **Spotify** station on the wheel, played through the game's own car audio. It adds a
**phone panel**: a small web page served by the mod, where you pick your playlists, search Spotify, skip songs and
set the volume while you drive.

> The phone panel speaks **English and Polish**: it follows your phone's language, and the **PL/EN** button switches it.

## Features

* **A station on the wheel**: "Spotify", with its own icon, next to the game's stations.
* **Through the game's audio**: Spotify plays from the car's speakers like any station, with the game's radio volume
  and the car's sound. While you listen, Spotify on your PC is silenced so you only hear it in the game.
* **Phone panel**: open it on your phone (same Wi-Fi) and you get:
  * your playlists and Liked Songs, one tap to play (optionally shuffled);
  * search for artists, albums and playlists;
  * play/pause, next and previous, the station's volume;
  * the song that's playing now.
* **Spotify in the background**: the Spotify app starts hidden with the game and is paused and closed when the game
  ends (even after a crash).
* **Follows the radio**: tune to it and Spotify plays, tune away or leave the car and it pauses.
* **Song and artists on the wheel**: the title and the artists of what's playing, live.
* **Controller**: hold d-pad left (the radio wheel) and press **B** for the next song, **X** for the previous one,
  **Y** for the next playlist (its name shows on the wheel for a few seconds), **RT** / **LT** for the station's volume.
* **As loud as the game's stations**: your music is matched to the game's loudness. Local files are measured and
  turned down to the same level.
* **Album cover (optional)**: the station's icon can show the cover of the song.
* **Dances to the beat**: your character's in-car dance follows the real tempo of the song.
* **Any game language**: the station is found whatever language the game is set to.

## Requirements

* GTA VI, the Xbox Series build **1.0.2.1**, running on PC under **[larp](https://github.com/larpcity/larp)**. Other
  runtimes for that build may work through an .asi loader (untested). On any other game build the mod logs it and
  changes nothing.
* **Windows 11**. Windows 10 is untested: capturing one app's audio needs a recent Windows.
* The **Spotify desktop app**, installed and signed in on the same PC as the game (not the web player). You don't
  have to open it: the mod starts it hidden with the game and closes it when the game ends.
* **For the phone panel: Spotify Premium.** Spotify only lets apps start playback on Premium accounts. Without
  Premium the station still works; you then choose music in the Spotify app itself.
* For the phone panel: a free **Spotify developer app** (two minutes, once; see below) and a phone on the same
  network as the PC.

## Install

1. Get `vice_spotify.asi`: download it from [Releases](../../releases), or [build it](#building-from-source).
2. Close the game.
3. Copy `vice_spotify.asi` into the folder your runtime loads mods from:
   * **larp**: the `mods` folder next to `larp.exe` (create it if it isn't there).
   * **Other runtimes** (untested): an .asi loader such as [VISE](https://github.com/letilav0/VISE) (its `plugins\`
     folder) or [ViceASI](https://github.com/PEVsufferer/ViceASI).
4. Start Spotify, then start the game. Get in a car, open the radio wheel and pick **Spotify**.

That's the whole install for the station itself. If you also had the original GTA VI Spotify Radio installed, remove
its `vi_radio.asi` / `vi_radio.dll` first: both would try to run the station (only one does), and they share the
`vi_radio_*` settings files.

## Set up the phone panel

You do this once. The panel needs your own Spotify developer app, because Spotify limits how many requests a shared
app may send; with your own app, the limit is yours alone.

### 1. Create a Spotify app

1. Go to **[developer.spotify.com/dashboard](https://developer.spotify.com/dashboard)** and log in with your Spotify
   account.
2. Click **Create app**. Name and description can be anything (for example *Vice-Spotify*).
3. Under **Redirect URIs** add exactly:
   ```
   http://127.0.0.1:8787/callback
   ```
   (if you changed `panel_port`, use that port instead of 8787).
4. Under **Which API/SDKs are you planning to use?** tick **Web API**.
5. Accept the terms and click **Save**.
6. Open the app's **Settings** and copy the **Client ID** (32 letters and digits). You don't need the Client Secret:
   the mod logs in with PKCE, the method meant for apps without a secret.

The app is in *development mode*, which is fine: the account that created it can always use it. To let someone else
use **your** app, add their Spotify e-mail under **User Management**. It's simpler if everyone makes their own.

### 2. Open the panel

Start the game. In the mods folder, next to `vice_spotify.asi`, you'll find **`vi_radio_panel.txt`** with the panel's
address and a 4-digit PIN, for example:

```
Address / Adres: http://192.168.0.10:8787
PIN:             1234
```

Open that address in your phone's browser and enter the PIN. The first time, Windows may ask whether `larp.exe` may
accept connections: allow it on **private networks**.

### 3. Enter the Client ID and log in

1. The panel shows a **First setup** card. Paste your Client ID and tap **Save**.
2. On **the PC running the game**, open **`http://127.0.0.1:8787/login`** in a browser, log in to Spotify and
   accept. This step has to be on the PC: after you log in, Spotify sends the browser back to `127.0.0.1`, which is
   the PC itself.
3. You'll see *"Connected to Spotify"*. Back on the phone, your playlists appear.

The login is kept in `vi_radio_spotify_token.json`, so next time the panel is ready right away.

## Using it

* **Pick music**: tap a playlist (or *Liked Songs*), or **Search**. Tick **Shuffle**
  first if you want it shuffled. The
  panel starts it in the Spotify app on your PC.
* **Hear it in the game**: tune the car radio to **Spotify**. Spotify on the PC goes quiet and the music comes from
  the car. Leave the station and Spotify pauses after a moment; come back and it resumes.
* **Skip**: the panel's ⏮ ⏭ buttons, the controller (hold d-pad left + **B** / **X**), or your keyboard's media keys.
* **Next playlist from the controller**: hold d-pad left + **Y**. The playlist's name and its number (e.g.
  *Playlist 2/5*) show on the wheel for a few seconds. Which playlists: tap the **☆** next to them in the panel; with
  none starred, Y goes through Liked Songs and all your playlists. Shuffle follows the panel's **Shuffle** setting of the
  last playlist you started.
* **Volume**: the panel's slider sets the station's volume in the game (0–150%), or hold d-pad left + **RT** / **LT**
  for 10% up / down (shown on the wheel for 2 s).
* The panel's badge says **on air** while the car radio plays the station.

The phone only controls Spotify; the sound always comes from the PC, through the Spotify app the mod starts hidden in
the background (logged in to the same account as the panel). To see its window, open Spotify as usual.

## Settings

Put them in a text file **`vi_radio.toml`** next to `vice_spotify.asi`, one per line, e.g. `album_art = true`. All are
optional.

| Setting | Default | What it does |
|---|---|---|
| `panel_port = 8787` | 8787 | Port of the phone panel. Change the redirect URI in your Spotify app to match. |
| `panel_lan = false` | true | Panel only on this PC (`127.0.0.1`), not on your home network. |
| `spotify_autostart = false` | true | Don't start the Spotify app (hidden) with the game. |
| `spotify_close_on_exit = false` | true | Only pause Spotify when the game ends, don't close it. |
| `album_art = true` | false | The station's icon shows the cover of the song. |
| `controller_skip = false` | true | Turns off the controller buttons (d-pad left + B / X / Y / RT / LT). |
| `pause_on_start = false` | true | Don't pause a Spotify that's already playing when the game world loads. |
| `normalize_local_files = false` | true | Don't turn loud local files down. |
| `local_files_lufs = -11` | -14 | Loudness target for local files (-11 matches Spotify's *Loud*, -19 *Quiet*). |

Keep Spotify's **Normalize volume** on (Settings > Playback, level *Normal*): streamed songs then come out as loud as
the game's stations.

**Your own icon:** an optional `icon_rgba.bin` next to the mod replaces the built-in Spotify icon. With Python and
Pillow: `python tools/make_icon.py picture.png icon_rgba.bin`.

**Updates:** this fork doesn't update itself (the original's updater would replace it with the original). Download
new versions from Releases.

**Uninstall:** delete `vice_spotify.asi` and the `vi_radio*` files next to it. To also revoke the panel's access, remove
the app at [spotify.com/account/apps](https://www.spotify.com/account/apps/) or delete it in the developer dashboard.

## Troubleshooting

Everything the mod does is written to **`vi_radio.log`** next to it. Look there first.

| Problem | What to do |
|---|---|
| No Spotify station on the wheel | Check `vi_radio.log`: it says whether your game build is supported. The mod has to be in the right `mods` folder. |
| The station is there but silent | Spotify desktop app must be running and playing. Its sound is taken from the app itself, not your speakers. |
| Music plays from the PC, not the car | The car radio isn't on the Spotify station yet. Spotify is only silenced while the station plays. |
| Spotify stays silent on the PC after the game | It is restored on exit; after a crash, the next start puts it back. Or raise Spotify in the Windows volume mixer. |
| Phone can't open the panel | Same Wi-Fi as the PC; allow `larp.exe` in Windows Firewall (private networks); use the address in `vi_radio_panel.txt`. |
| *Set your Client ID first* / *Log in to Spotify on the PC* | Do [step 3](#3-enter-the-client-id-and-log-in). |
| Spotify login says *INVALID_CLIENT: Invalid redirect URI* | The redirect URI in your Spotify app must be exactly `http://127.0.0.1:8787/callback` (`127.0.0.1`, not `localhost`). |
| *No Spotify app on this PC* when you tap a playlist | The mod starts Spotify itself and waits up to 30 s. If it still fails, open Spotify on the PC, make sure you're logged in, and play anything once. |
| Playlist doesn't start, error *Premium required* | Starting playback from apps needs Spotify Premium. |
| The panel's PIN doesn't work | The PIN is in `vi_radio_panel.txt` (and `vi_radio.log`). After 5 wrong tries in a minute each try waits 3 s. |

## What it touches

* **The running game's memory**, while it runs: a copy of a station for the wheel, its name and icon, the song text,
  the dance, and the audio of that one station. No game file is changed.
* **Spotify's volume and mute in the Windows mixer**: while the station plays, Spotify's own output is turned down
  to -80 dB and unmuted, so you only hear it through the game. It's put back when you tune away or close the game
  (the old volume is kept in `vi_radio_spotify_volume.txt` in case of a crash).
* **The Spotify app**: started hidden with the game (if it isn't running), paused and closed when the game ends
  (`spotify_close_on_exit = false`: only paused). A small helper process (`rundll32`) waits for the game to end to do that.
* **Spotify's playback**, through Windows' media controls (the ones your media keys use): play, pause, skip. Song
  title and artists are read from those controls and from Spotify's window (read-only).
* **Spotify's audio**, captured from the Spotify process only (not your other apps or the microphone).
* **Your controller**, read-only, through XInput: to see d-pad left + B / X / Y / RT / LT.
* **Your local files**, read-only: Spotify's list of them is read, and each file is measured once for loudness.
* **The network**:
  * a small web server for the phone panel on port 8787, on your local network (or this PC only with
    `panel_lan = false`). Every request needs the PIN; logging in to Spotify is only accepted from the PC itself;
  * Spotify's own servers (`accounts.spotify.com`, `api.spotify.com`), with **your** Client ID, to log in, list your
    playlists, search and start playback. Nothing else is contacted and nothing is sent anywhere else.
* **Files next to the mod**: `vi_radio.log`, `vi_radio_panel.txt` (address and PIN), `vi_radio_plus.json` (PIN,
  volume, last playlist), `vi_radio_spotify_token.json` (your Client ID and Spotify login: keep it private),
  `vi_radio_state.json`, `vi_radio_spotify_volume.txt`, `vi_radio_loudness.txt`.

## How it works

* **The station** is a copy of one of the game's stations, made at start-up and added to the wheel with its own name
  and icon.
* **The audio:** the game still streams one of its own songs for the copy (the "carrier"). The mod hooks the game's
  wave player, and each mixer tick it overwrites the carrier's decoded audio with Spotify's, captured from the Spotify
  process. Everything after that is the game's own mixing: car, distance, volume, effects.
* **The loudness:** the carrier's headroom is undone so your music plays at the same -14 LUFS as the game's songs.
* **Song text:** the wheel's title and artist lookups for this station are answered with the current song.
* **The panel:** a tiny HTTP server inside the mod. It controls the Spotify app through Windows' media controls, and
  lists and starts playlists through the Spotify Web API (OAuth with PKCE, your own Client ID), always on the Spotify
  app of this PC.

## Building from source

Needs Rust (MSVC toolchain) through rustup. `asi/rust-toolchain.toml` pins the compiler version.

```
cd asi
cargo build --release
```

The result is `asi/target/release/vice_spotify.dll`; rename it to `vice_spotify.asi`. Tests: `cargo test --release --lib`.

## Credits

* **[GTA VI Spotify Radio](https://github.com/c4k3ss/GTA-VI-Spotify-Radio)** by c4k3ss: the original mod this fork
  is built on (the station, audio, song text, icon, dance and controller skip).
* **[VI-Patch](https://github.com/ZiZc3/VI-Patch)** (PS5): the custom radio's wave player method.
* **[larp](https://github.com/larpcity/larp)**: runs the game on PC and loads the `mods` folder.
* Inspired by the phone control of the Forza Horizon Spotify radio mods.

## License

[MIT](LICENSE), like the original. Not affiliated with Rockstar Games, Take-Two Interactive or Spotify. Contains no
game files or game code. Spotify is a trademark of Spotify AB.
