# CofeStory User Manual

[한국어](USER_MANUAL.md) | **English**

CofeStory is a home-brewing journal that you run as a server on your computer or NAS and **use in a web browser**. All your records are stored on your own device.

> The app's interface is in Korean, so the screenshots show Korean text. This manual gives each on-screen label in Korean next to its English meaning.

1. [Download and Run the Server](#1-download-and-run-the-server)
2. [Access from Your Phone](#2-access-from-your-phone)
3. [Navigation and Live Updates](#3-navigation-and-live-updates)
4. [Equipment and Grinder Calibration](#4-equipment-and-grinder-calibration)
5. [Beans and Number Archiving](#5-beans-and-number-archiving)
6. [Recipes, Timer, and Brewing Notes](#6-recipes-timer-and-brewing-notes)
7. [Utilities, AI Assistant, and MCP](#7-utilities-ai-assistant-and-mcp)
8. [Settings, Cloud Sync, and Backup](#8-settings-cloud-sync-and-backup)
9. [FAQ](#9-faq)

---

## 1. Download and Run the Server

Download the file for your operating system from the [latest release](https://github.com/Othkkartho/CofeStory/releases/latest).

| OS | File |
| :--- | :--- |
| Windows (x86_64) | `cofestory-server-windows-x86_64.zip` |
| macOS (Apple Silicon and Intel) | `cofestory-server-macos-universal.tar.gz` |
| Linux (x86_64) | `cofestory-server-linux-x86_64.tar.gz` |

With `--open`, your browser opens automatically when the server starts. If it does not, go to <http://localhost:3000>. To stop the server, press `Ctrl+C` in the terminal where it is running.

> Your data is saved in a `data` folder inside **the folder where you run the command**. Always run the server from the same folder.

### Windows

1. Extract the ZIP file to a folder of your choice, such as `C:\CofeStory`.
2. Run the server in PowerShell.

   ```powershell
   cd C:\CofeStory
   .\cofestory-server.exe --open
   ```

3. If a firewall prompt appears, allow access on **private networks**. Your phone needs this to connect.

### macOS

```bash
mkdir -p ~/CofeStory && cd ~/CofeStory
tar -xzf ~/Downloads/cofestory-server-macos-universal.tar.gz
xattr -d com.apple.quarantine cofestory-server
./cofestory-server --open
```

The `xattr` command lifts the block macOS places on files downloaded from the internet. If it says `No such xattr`, the file is not blocked and you can continue.

### Linux

```bash
mkdir -p ~/cofestory && cd ~/cofestory
curl -LO https://github.com/Othkkartho/CofeStory/releases/latest/download/cofestory-server-linux-x86_64.tar.gz
tar -xzf cofestory-server-linux-x86_64.tar.gz
./cofestory-server --open
```

On a NAS or a server without a display, leave out `--open`.

### Docker (NAS or Home Server)

```bash
git clone https://github.com/Othkkartho/CofeStory.git
cd CofeStory
cp docker/.env.example docker/.env
docker compose -f docker/docker-compose.yml up --build -d
```

To change the port or data folder, edit `COFESTORY_PORT` and `COFESTORY_DATA_DIR` in `docker/.env`. The default data folder is `docker/data`.

### Changing the Port and Data Location

| Environment variable | Default | Description |
| :--- | :--- | :--- |
| `COFESTORY_BIND` | `0.0.0.0:3000` | The `IP:port` to listen on. Use `127.0.0.1:3000` to allow access from this computer only. |
| `COFESTORY_DB_PATH` | `./data/cofestory.db` | Path to the data file |

```powershell
# Windows PowerShell
$env:COFESTORY_BIND = "0.0.0.0:8080"
$env:COFESTORY_DB_PATH = "C:\CofeStory\data\cofestory.db"
.\cofestory-server.exe --open
```

```bash
# macOS / Linux
COFESTORY_BIND=0.0.0.0:8080 COFESTORY_DB_PATH="$HOME/cofestory/data/cofestory.db" ./cofestory-server --open
```

> **Security**: the CofeStory web interface has no login. Use it only on your home network, and do not expose it to the internet through router port forwarding. For access away from home, we recommend a VPN such as Tailscale.

---

## 2. Access from Your Phone

1. Find the IP address of the PC or NAS running the server.
   - **Windows**: run `ipconfig` in PowerShell and look for `IPv4 Address`
   - **macOS**: run `ipconfig getifaddr en0` in Terminal, or check the Wi-Fi details in System Settings
   - **Linux**: run `hostname -I` in a terminal
2. Connect your phone to the **same Wi-Fi**.
3. Open `http://<IP>:3000` in your phone's browser, for example `http://192.168.0.10:3000`.

**Add a shortcut to your home screen**

- iPhone (Safari): Share button → **Add to Home Screen**
- Android (Chrome): ⋮ menu → **Add to Home screen**

The shortcut stops working if your router assigns the server a new IP address. To avoid this, reserve a fixed IP for your PC or NAS in the router settings.

**Mobile layout**

- **Five bottom tabs**: Home (`홈`), Brewing (`브루잉`), Manage (`관리`), Utilities (`유틸`), and Settings (`설정`)
- **Top sub-tabs**: switch between the screens in the selected tab

| Bottom tab | Top sub-tabs |
| :--- | :--- |
| Brewing (`브루잉`) | Recipes (`레시피`) · Timer (`타이머`) · Brewing Notes (`브루잉 노트`) |
| Manage (`관리`) | Beans (`원두 관리`) · Equipment (`기물 관리`) |
| Utilities (`유틸`) | Flavor Wheel (`플레이버 휠`) · Coffee Varieties (`커피 품종`) · AI Assistant (`AI 어시스턴트`) |

<img src="../crates/cofestory-ui/assets/manual/mobile-home.png" alt="Mobile home screen with record counts, shortcuts, and five bottom tabs" width="260" />

*The mobile home screen. The bottom tabs are, from left to right, Home, Brewing, Manage, Utilities, and Settings.*

---

## 3. Navigation and Live Updates

- **Home screen**: the app opens on Home on both desktop and mobile. It shows your record counts and shortcuts to every feature.
- **Tutorial**: a five-step tour opens on your first visit. Select Skip (`건너뛰기`) to close it right away.
- **User manual**: select the `?` button for a short summary of each feature. On desktop, it is also available as Help (`도움말 (?)`) at the bottom of the side menu.
- **Live updates**: changes made on another device or by AI (MCP) appear within seconds, with no need to press `F5`. The server pushes changes in real time (SSE), and if the connection drops, the page checks for changes at regular intervals.

![Desktop home screen with the side menu, record counts, and feature shortcuts](../crates/cofestory-ui/assets/manual/home.png)

*The desktop home screen. The cards at the top count your recipes, brewing notes, active beans, and equipment.*

---

## 4. Equipment and Grinder Calibration

Go to Manage → Equipment → + Add Equipment (`관리 → 기물 관리 → + 기물 추가`) to register grinders, drippers, and filters.

**Dripper and filter compatibility**: once you set a dripper's type, recipes show only the filters that fit it.

| Dripper type | Filters shown |
| :--- | :--- |
| Cone (`콘`) | Cone |
| Flat-bottom (`플랫바텀`) | Flat-bottom |
| Hybrid (`하이브리드`) | Cone, flat-bottom |

**Grinder calibration (optional)**

1. When adding or editing a grinder, enter its **maximum number of clicks**.
2. Enter the clicks and microns (µm) for **three reference points**, for example `10.5 clicks = 320 µm`.
3. Save, then select View Details (`자세히 보기`) on the grinder's card.

- Clicks accept **one decimal place**, such as `24.5`. Microns must be whole numbers.
- Each reference point needs a different click value, and microns must increase as clicks increase.

**Converting between clicks and microns**: in the details window, change the clicks to see the microns, or enter microns to get the nearest click setting. You can type the clicks, use the `−`/`+` buttons (0.1 steps), or drag the slider. To prevent accidental closing, clicking outside the window does nothing. Use the Close (`닫기`) button instead.

Converted values are **estimates** based on straight lines between your reference points.

![Click and micron converter for a Comandante C40 grinder](../crates/cofestory-ui/assets/manual/equipment-calibration.png)

*The grinder details window. Enter clicks (`클릭 수`) on the left or microns (`마이크론`) on the right to convert between them.*

---

## 5. Beans and Number Archiving

Go to Manage → Beans → + Add Beans (`관리 → 원두 관리 → + 원두 추가`). Only the **product name** is required.

**Automatic numbers**

- Each new bean is numbered automatically, as in `#1 - Bean name`.
- A number is **never reused**, even after you delete the bean, so you can safely write it on a bag or canister.
- Turn numbering on or off on the Beans screen or in Settings → General (`설정 → 일반`). Turning it off hides the numbers, and beans added while it is off do not get one.
- Search for `#1` or `1` to find the bean with that number.

**Field editor**: bean details are grouped into four collapsible sections.

- Green coffee and origin (`생두 · 산지 정보`), roasting (`로스팅 정보`), and quality (`원두 품질 지표`): use **Edit Fields** (`필드 편집`) in each section to hide fields you do not need. Hiding a field does not erase its value.
- Description and notes (`설명 · 메모`): always shown.

**Roasteries**: type a new name in the roaster field and it is added to your list automatically. You can rename or delete roasteries from the same dropdown, and a new name also applies to the beans linked to it.

**Finished beans**: when you run out of a bean, check Finished (`원두 소진`) instead of deleting it. Its records stay, and it is only removed from the bean picker in brewing notes.

**Bean picker order**: beans with the highest numbers come first. Beans without a number follow, most recently added first.

![Beans screen with three cards numbered 1 to 3](../crates/cofestory-ui/assets/manual/beans.png)

*The Beans screen. Each card shows the bean's number, roastery, roast date, days since roasting, and flavors.*

---

## 6. Recipes, Timer, and Brewing Notes

Use a **recipe** for the values that stay the same every time, and a **brewing note** for the values that change with each brew.

### Recipes

- Choose **hot or iced** (`핫 / 아이스`). For iced recipes, you can also record the amount of ice.
- Enter the coffee dose, water temperature, and the water amount and interval for each pour. The ratio and total water are calculated for you.
- Turn on **switch dripper** (`스위치 드리퍼`) to set, for each pour, whether the valve is open or closed and when it opens.

**Variation recipes**

For drinks with added milk, condensed milk, tonic water, and so on, set the recipe category to Variation (`바리에이션`).

1. Pick a preset to fill in its ingredients: café au lait (`카페오레`), iced café au lait (`아이스 카페오레`), condensed milk drip (`연유 드립`), drip tonic (`드립 토닉`), or einspänner (`아인슈페너`). This replaces the current ingredient list.
2. Select + Add Ingredient (`+ 재료 추가`) to add more, and edit the name, amount, unit, temperature, and notes.
3. Choose **when to add** each ingredient. Before brewing (`추출 전`) is for ingredients that go into the server or cup first, and after brewing (`추출 후`) is for those added once the brew is done.

- Ingredient amounts are not included in the coffee-to-water ratio.
- Saving the recipe as Standard Brewing (`일반 브루잉`) deletes its ingredients. Until you save, you can switch back to Variation and keep them.

**Search and filters**

- **Multiple words**: finds recipes that contain every word you type, in any order, for example `클라리멘토 콘` ("Clarimento cone").
- **Korean initial consonants**: typing only the initial consonants, such as `ㅋㄹㄹㅁㅌ`, finds `클라리멘토` ("Clarimento").
- **Filters**: narrow the list by brewing method, **recipe category** (standard or variation), **dripper**, or **dripper type** (cone, flat-bottom, hybrid, or switch). Your choices are remembered, and Reset (`초기화`) clears them all.
- The dripper type comes from your registered equipment. If none is set, it is guessed from the dripper's name.

![Detail view of a café au lait variation recipe with milk and brew steps](../crates/cofestory-ui/assets/manual/recipes.png)

*A café au lait variation recipe. It lists the added milk, the ratio, and each pour (`푸어`) and wait (`대기`) step.*

### Timer

- The **drip track** (`드립`) shows when to pour (blue) and when to wait (orange). The **switch track** (`스위치`) shows when the valve is open or closed.
- **Time marks** below the tracks show when each pour starts and finishes, when the valve changes, and the target time. Marks you have passed are highlighted. They are staggered across rows for readability, and you can swipe sideways when there are many.
- For variation recipes, the pour-by-pour guide (`차수별 가이드`) begins with the ingredients to prepare and ends with the ones to add.
- An on-screen countdown starts **10 seconds before** each switch change.
- When the brew ends, select Write a Brewing Note from This Brew (`이 추출로 브루잉 노트 작성 →`) to carry on with your record.

![Brewing timer with a drip track, a switch track, and time marks](../crates/cofestory-ui/assets/manual/timer.png)

*The timer for a switch recipe. Both tracks share one time axis, and the valve goes from closed (`닫힘`) to open (`열림`) at 00:35.*

### Brewing Notes

- Choose a recipe and one of your beans, then record the grind size, water temperature, coffee dose, and water amount.
- Enter the **beverage weight** (`최종 추출량`) and **strength (TDS)** to calculate the extraction yield (EY) automatically.

  > EY (%) = beverage weight (g) × TDS (%) ÷ coffee dose (g)
  > Example: 210 g × 1.38% ÷ 16 g ≈ 18.11%

- There are two scoring methods. Set the default in Settings → General (`설정 → 일반`).

| Method | Scoring |
| :--- | :--- |
| Standard (`기존`) | Aroma, acidity, sweetness, bitterness, and body from 1 to 5 each, plus an overall score from 0 to 100 that you enter yourself |
| CoE | Eight attributes from 0 to 8 each, added to a base of 36 for an automatic total out of 100 |

![Brewing notes list with TDS, extraction yield, scores, and a radar chart](../crates/cofestory-ui/assets/manual/notes.png)

*The brewing notes list. Each card shows TDS, extraction yield (`수율`), the overall score (`종합`), and a five-axis flavor chart.*

---

## 7. Utilities, AI Assistant, and MCP

- **Flavor Wheel** (`플레이버 휠`): select a flavor to see its definition and reference samples from the World Coffee Research (WCR) Sensory Lexicon.
- **Coffee Varieties** (`커피 품종`): explore the Arabica and Robusta family trees and follow links to the official WCR pages.

![WCR lexicon entry for rose above the flavor wheel](../crates/cofestory-ui/assets/manual/flavor-wheel.png)

*The entry for rose, with its reference sample (`기준 시료`), intensity (`강도`), and preparation (`준비 방법`) above the wheel.*

### AI Assistant

1. Go to Settings → AI → In-App Assistant (`설정 → AI 연동 → 앱 내 어시스턴트`) and choose a provider: Claude, Gemini, ChatGPT, or a local LLM.
2. Enter your API key, choose a model, and save. Ollama and LM Studio usually do not need a key.
3. Chat in Utilities → AI Assistant (`유틸 → AI 어시스턴트`). For example: "Summarize the beans I have."

With a cloud AI provider, your conversation and any records the AI looks up are sent to that company, and API charges may apply.

### Connecting Claude Desktop and Other Apps (MCP)

1. Go to Settings → AI → PC Clients (`설정 → AI 연동 → PC 클라이언트`) and choose your app.
2. Copy the configuration shown, paste it into that app's MCP settings, and restart the app.
3. You can **look up beans by number**, for example "Tell me about bean #3."

### Read-Only Mode

Turn this on in Settings → AI (`설정 → AI 연동`) to limit every AI to viewing your records. When it is off, AI can create and edit records, but it **can never delete them**.

---

## 8. Settings, Cloud Sync, and Backup

| Tab | Contents |
| :--- | :--- |
| General (`일반`) | Theme, default scoring method, bean number archiving, manual and tutorial |
| Sync (`동기화`) | Cloud sync |
| Backup (`백업`) | JSON export and import |
| AI (`AI 연동`) | AI assistant, MCP, read-only mode |

### Cloud Sync

1. In Settings → Sync (`설정 → 동기화`), choose **when to sync** (`동기화 시점`): manually (`수동`), on save (`저장 시`), or on exit (`종료 시`).
2. Choose a **storage type** (`저장소 방식`) and fill in its details.
3. Select Save Settings (`설정 저장`) to save without syncing, or Sync Now (`지금 동기화`) to sync right away. Automatic sync then uses the storage you last saved or synced successfully.

| Storage | What you need |
| :--- | :--- |
| Google Drive, OneDrive, Dropbox | A synced folder path (recommended) or an API key |
| Local path (`로컬 경로 (Local FS)`) | A folder path |
| WebDAV | Address, username, and password |

If the same record exists on both sides, the **most recent edit** is kept.

![Sync settings with timing, storage type, and connection method options](../crates/cofestory-ui/assets/manual/sync-settings.png)

*The Sync tab with Google Drive and the synced folder option selected. Detected folders appear below the path field.*

### Connecting Google Drive, OneDrive, or Dropbox

**Synced folder (recommended)**

1. On the computer running the CofeStory server, install the Google Drive, OneDrive, or Dropbox desktop app and sign in.
2. Under connection method (`연결 방식`), choose Synced Folder (`동기화 폴더 지정`).
3. Select a path under Detected Folders (`감지된 폴더`) or type one, for example `G:\My Drive\CofeStory`.
4. Select Sync Now (`지금 동기화`).

CofeStory saves `CofeStoryData/snapshot.json` in that folder, and the desktop app uploads it for you. Set the sync timing to on save (`저장 시`) to sync every time you change a record.

> **The path is on the server's computer**: even if you are using a phone or another PC, enter a folder that the server can access. With Docker, enter the path inside the container of a folder you have mounted.

**API key**

Use this option (`API 키 연결`) when you cannot install the desktop app. Enter the API key (access token) issued by your cloud provider and the remote root path (`/` by default).

- The key is kept only in secure storage and is never shown again. Once it is saved, leave the field blank to keep using it.
- Select Delete Saved Key (`저장된 키 삭제`) to remove it at any time.
- Sync fails once the provider's token expires, so you will need to enter a new key.

**Quota guard**: if your cloud storage reports that you are over its usage limit (HTTP 403 or 429), sync stops for the rest of the day and resumes the next day. To turn it back on sooner, you must accept a warning about possible charges.

### JSON Backup

- **Export** (`내보내기`): saves your recipes, brewing notes, equipment, beans (including images), and roasteries to a single file. Sync settings, passwords, and API keys are not included.
- **Import: Merge** (`가져오기 · 병합`): combines the backup with your current data. Where records overlap, the most recent edit is kept.
- **Import: Replace All** (`가져오기 · 전체 덮어쓰기`): **deletes all your current data** and replaces it with the backup. Export your data first.

---

## 9. FAQ

**The server fails to start with `failed to bind TCP listener`.**
Another program is using port 3000. Check whether CofeStory is already running, or change the port with [`COFESTORY_BIND`](#changing-the-port-and-data-location).

**I can't connect from my phone.**
Check that both devices are on the same Wi-Fi, that the address starts with `http` and not `https`, and that your PC's firewall allows port 3000. Guest Wi-Fi networks often block connections between devices.

**Where is my data file?**
It is `data/cofestory.db` in the folder where you run the server, or `docker/data` by default with Docker. To back it up by copying, stop the server first and copy the entire `data` folder.

**All my records suddenly disappeared.**
You most likely started the server from a different folder, which created a new data file. Run it from the original folder, or set `COFESTORY_DB_PATH` to the full path.

**How do I update to a new version?**
Export a JSON backup, stop the server, and replace only the executable. Leave the `data` folder as it is.

**macOS says the app is from an "unidentified developer" or "is damaged."**
Run this command in the folder that contains the executable, then start the server again.

```bash
xattr -d com.apple.quarantine cofestory-server
```

**I want to see the tutorial again.**
Go to Settings → General → Replay Tutorial (`설정 → 일반 → 튜토리얼 다시 보기`), or select View Tutorial (`튜토리얼 보기`) on the Home screen.
