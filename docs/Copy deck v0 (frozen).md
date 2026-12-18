# Copy deck v0 (frozen)

Updated 16 Dec 2026: the word "brain" is replaced by "AI model" in the interface (owner approved Q94 and Q93). Snapshot of every user-facing string in the clickable prototype on 15 Dec 2026. Source of truth for wording in the PRD, Implementation Document and Tauri build. Generated from `design/prototype/src/copy.ts`, `nudges.ts` (nudge and error catalogs) and, for the appendix, string literals found in the other source files. Wording changes after this date need the owner's approval and an edit to this file.

Rules in force: plain words, no jargon, no blame, short sentences; buttons are verbs; toasts last 5 s; errors say what happened, what stays safe, and what to do next.

## 1. Core copy (copy.ts)

| Key | Text |
|---|---|
| mascotLabel.idle | Qaebo is ready |
| mascotLabel.greeting | Qaebo says hi |
| mascotLabel.listening | Qaebo is listening |
| mascotLabel.thinking | Qaebo is thinking |
| mascotLabel.working | Qaebo is writing |
| mascotLabel.planning | Qaebo is planning |
| mascotLabel.inspecting | Qaebo is reviewing |
| mascotLabel.success | Done |
| mascotLabel.problem | Qaebo hit a problem |
| mascotLabel.refusal | Qaebo can’t do that |
| mascotLabel.focus | Focus time |
| mascotLabel.break | Break time |
| mascotLabel.warming | Qaebo is warming up |
| openChat | Open chat with Qaebo |
| closeChat | Close chat |
| menuLabel | Companion menu |
| modeGroup | Mode |
| modes.test.name | Test |
| modes.test.icon | flask-conical |
| modes.test.desc | Test cases, test data, and Playwright scripts. |
| modes.test.empty | What should we test? |
| modes.test.starters | Draft test cases / Generate test data / Draft a test plan / Write a Playwright script / Review my script |
| modes.plan.name | Plan |
| modes.plan.icon | list-checks |
| modes.plan.desc | Analyze a requirement and plan your testing. |
| modes.plan.empty | Paste a requirement or tell me what changed. |
| modes.plan.starters | Analyze a requirement / Plan my testing / Urgent change |
| modes.note.name | Note |
| modes.note.icon | file-text |
| modes.note.desc | Notes, tasks, and drafts to remember. |
| modes.note.empty | What would you like to remember? |
| modes.note.starters | Write a note / Add a task / Draft an email / Open Notepad |
| starterPrompts.Draft test cases | Draft test cases for  |
| starterPrompts.Generate test data | Generate test data for  |
| starterPrompts.Draft a test plan | Draft a test plan for  |
| starterPrompts.Write a Playwright script | Write a Playwright script that  |
| starterPrompts.Review my script | Review this script:  |
| starterPrompts.Analyze a requirement | Analyze this requirement:  |
| starterPrompts.Plan my testing | Plan my testing for  |
| starterPrompts.Urgent change | Urgent change:  |
| starterPrompts.Write a note | Note:  |
| starterPrompts.Add a task | Task:  |
| starterPrompts.Draft an email | Draft an email about  |
| starterPrompts.Open Notepad | Open Notepad |
| general | General |
| artifacts | Artifacts |
| artifactsSub | Things you saved |
| menuButton | Menu |
| search | Search |
| noMatch | No match. |
| noRecents | No recent chat yet. |
| untitled | New conversation |
| justNow | Just now |
| newChatStarted | New chat started |
| undo | Undo |
| back | Back |
| menu.newChat | New chat |
| menu.recentChats | History |
| menu.modes | Modes |
| menu.focus | Focus |
| menu.tasks | Tasks |
| menu.notes | Notes |
| menu.settings | Settings |
| menu.help | Help |
| menu.recent | Recently saved |
| menu.testCases | Test cases |
| menu.plans | Test plans |
| menu.bugTickets | Bug tickets |
| menu.archived | Archive |
| menu.trash | Trash |
| inputPlaceholder | Type your message… |
| inputLabel | Message |
| send | Send |
| stop | Stop |
| dictate | Dictate |
| stopDictating | Stop dictating |
| sendDisabledTip | Type a message to send |
| listening | Listening… |
| processing | Finishing up… |
| micExplain | Qaebo needs your microphone to hear you. Windows will ask once. |
| micContinue | Continue |
| micBlocked | Qaebo can’t hear you. |
| micHowTo | How to allow |
| typeInstead | Type instead |
| modeSwitched() | Switched to 3 mode  (sample) |
| tipModes | Tip: switch modes in the menu. Your chat stays. |
| dismiss | Dismiss |
| save | Save |
| copy | Copy |
| saved | Saved to Artifacts |
| copied | Copied |
| view | View |
| stopped | Stopped. |
| resume | Resume |
| placeholder | This screen arrives in a later slice of the prototype. |
| notch.ready | Answer ready |
| notch.thinking | Thinking |
| notch.listening | Listening |
| notch.open | Open |
| focusUi.title | Focus |
| focusUi.switchT | Focus |
| focusUi.switchD | Show the shift timer and your tasks beside Qaebo. |
| focusUi.shift | Work shift |
| focusUi.fmt | Time format |
| focusUi.fmtD | How times are shown and entered. |
| focusUi.h12 | 12-hour |
| focusUi.h24 | 24-hour |
| focusUi.tin | Time in |
| focusUi.tinD | When your work shift starts. |
| focusUi.lunch | Lunch |
| focusUi.lunchS | Lunch starts |
| focusUi.lunchSD | When your lunch begins. |
| focusUi.lunchE | Lunch ends |
| focusUi.lunchED | When your lunch is over. |
| focusUi.tout | Time out |
| focusUi.toutD | When your work shift ends. |
| focusUi.ot | Overtime (optional) |
| focusUi.otT | Overtime |
| focusUi.otD | Keep counting after Time out. |
| focusUi.otUntil | Overtime until |
| focusUi.otUntilD | Stops by itself at this time. |
| focusUi.tasks | Tasks |
| focusUi.add | Add a task |
| focusUi.addPh | Task name |
| focusUi.more() | + 3 more  (sample) |
| focusUi.less | Show less |
| focusUi.stop | End shift |
| focusUi.endBtn | End shift |
| focusUi.showTasks | Show tasks |
| focusUi.hideTasks | Hide tasks |
| focusUi.endsAt() | Ends 3  (sample) |
| focusUi.backAt() | Back at 3  (sample) |
| focusUi.until() | Until 3  (sample) |
| focusUi.over | Your shift has already ended. |
| focusUi.ended | Your shift has ended. |
| focusUi.startTitle | Start your work shift? |
| focusUi.startBody | A strip above the chat box shows your clock and tasks until it ends. |
| focusUi.start | Start |
| focusUi.stopTitle | End your work shift? |
| focusUi.stopBody | Your chats and files stay. The shift clock stops and the strip goes away. Your tasks stay in your task list. |
| focusUi.cancel | Keep working |
| focusUi.end | End shift |
| focusUi.errOut | Time out must be after Time in. |
| focusUi.errLunch | Lunch must fall inside your work shift. |
| focusUi.errLen | Lunch must be between 5 minutes and 3 hours. |
| focusUi.errOt | Overtime must end after Time out. |
| focusUi.errTime | Enter a time like 9:00. |
| settings.title | Settings |
| settings.close | Close settings |
| settings.appearance | Appearance |
| settings.followTheme | Use Windows theme |
| settings.followThemeDesc | Match the light or dark setting of Windows. |
| settings.darkMode | Dark mode |
| settings.darkModeDesc | Switch between light and dark. |
| settings.darkModeLocked | Turn off Use Windows theme to choose. |
| settings.motion | Motion |
| settings.followMotion | Use Windows motion setting |
| settings.followMotionDesc | Match the animation setting of Windows. |
| settings.reduceMotion | Reduce motion |
| settings.reduceMotionDesc | Fewer animations and still images. |
| settings.reduceMotionLocked | Turn off Use Windows motion setting to choose. |
| settings.theme | Theme |
| settings.themeDesc | Choose how Qaebo looks. |
| settings.light | Light |
| settings.dark | Dark |
| settings.system | System |
| settings.motionLevel | Animations |
| settings.motionDesc | Amount of movement. |
| settings.full | Full |
| settings.reduced | Reduced |
| settings.notchTitle | Notch mode |
| settings.notchLabel | Notch mode |
| settings.notchDesc | Keep Qaebo at the top center of the screen. |
| settings.voice | Response and nudges |
| settings.response | Response |
| settings.responseDesc | How Qaebo words its answers. Applies to your next answers. |
| settings.responses.default | Default |
| settings.responses.concise | Concise |
| settings.responses.formal | Formal |
| settings.responses.explanatory | Explanatory |
| settings.nudges | Nudges |
| settings.nudgesDesc | How often Qaebo offers hints. |
| settings.nudgeLevels.default | Default |
| settings.nudgeLevels.minimal | Minimal |
| settings.nudgeLevels.proactive | Proactive |
| settings.shiftAlert | Shift end alert |
| settings.shiftAlertDesc | A Windows notification and a short cheer from Qaebo when your shift ends. |
| settings.privacy | Privacy |
| settings.offline | Offline |
| settings.offlineDesc | Nothing you type or save leaves this computer. |
| settings.onDevice | On this device |
| settings.aboutPrivacy | About privacy |
| settings.aboutPrivacyDesc | What is stored and where, in plain words. |
| settings.read | View details |
| settings.storage | Storage |
| settings.folder | Qaebo folder |
| settings.artifacts | Artifacts |
| settings.brain | AI model |
| settings.brainDesc | Bundled AI model, runs on this computer. |
| settings.maintenance | Maintenance |
| settings.setupAgain | Restart Qaebo |
| settings.setupAgainDesc | Close and reopen Qaebo. Your chats and files stay. |
| settings.run | Restart |
| settings.repair | Repair Qaebo |
| settings.repairDesc | Check files, models and data. Fixes what it can. |
| settings.repairBtn | Repair |
| settings.repairing | Repairing… |
| settings.tryAgain | Try again |
| settings.restartFailed | Qaebo could not restart. Your chats and files are safe. |
| settings.about | About |
| settings.version | Qaebo 0.1.0 |
| settings.versionDesc | Licences and third-party notices. |
| settings.view | View |
| settings.later | Arrives in a later slice. |
| settings.busyTitle | Qaebo is still working |
| settings.busyRestart | Restart anyway? |
| settings.busyRepair | Repair anyway? |
| settings.keepWorking | Keep working |
| settings.busyBody | This stops the current answer. Your chats and files stay. |

## 2. Nudges (9)

| Id | Text | Button | Shown at | Where |
|---|---|---|---|---|
| slow | This may run slower on this device. | Use anyway | all | Setup, AI model choice |
| framework | Playwright is the supported framework for now. |  | all | Chat, other framework |
| long | That is a lot. I used the most recent part. |  | all | Chat, very long input |
| tool | VS Code is not installed. | Open official website | all | Chat, open a tool |
| dictdl | Dictation needs a small download. | Download | all | Chat, first mic use |
| modes | Tip: switch modes in the menu. Your chat stays. | Open menu | default | Chat, fits another mode |
| save | Save this answer to Artifacts? | Save | proactive | Under an answer |
| focus | Your shift starts at 9:00. Start Focus? | Start Focus | proactive | By the mascot, at Time in |
| tasks | You have 3 open tasks due today. | Show tasks | proactive | Chat, once a day |

## 3. Errors (16)

| Id | Group | Kind | Title | Text | Buttons |
|---|---|---|---|---|---|
| brain | AI model and answers | Inline | Qaebo stopped answering | Your chat is safe. Restart Qaebo to keep going. | Restart |
| format | AI model and answers | Inline | I could not format that | The answer came out in a shape I cannot show. | Try again |
| ram | AI model and answers | Setup | Qaebo needs more free memory | Close some other apps, or choose a lighter AI model. | Choose a lighter AI model |
| na | AI model and answers | Toast | Not available yet. | This feature arrives in a later version. |  |
| paused | Downloads and setup | Setup | Download paused at 63 % | The connection dropped. Your progress is kept. | Resume |
| damaged | Downloads and setup | Setup | The file looks damaged | The download did not finish cleanly. | Download again |
| server | Downloads and setup | Setup | Can not reach the download server | Check your connection, or use a file you already have. | Use a file I already have / Try again |
| wrong | Downloads and setup | Banner | Something went wrong. Qaebo is recovering. | Your chats and files are safe. | Show details |
| hear | Dictation and tools | Inline | Qaebo can not hear you | Microphone access is off for Qaebo. | How to allow / Type instead |
| dl | Dictation and tools | Setup | Dictation needs a small download | It is a one-time download. | Download |
| vscode | Dictation and tools | Inline | VS Code is not installed | Qaebo can not open it. Download it only from the official website. | Open official website |
| refuse | Dictation and tools | Refusal | Qaebo can not do that | That could change or remove files outside Qaebo. | Use the safe option |
| save | Saving and data | Toast | Could not save | The folder is full or not available. | Choose another folder / Try again |
| repair | Saving and data | Dialog | Qaebo’s data needs repair | Some saved data could not be read. Repair keeps what it can and never touches your artifacts. | Repair / Not now |
| empty | Saving and data | Inline hint | Empty message | Type a message to send. |  |
| busy | Saving and data | Inline hint | Qaebo is busy | Wait for the answer, or stop it first. | Stop |

## 4. Appendix: strings written inline in other source files

These are not yet in `copy.ts`. They are frozen here as they stand. The Tauri build should move them into one string table. A few entries may be code messages rather than screen text; the PM or owner can strike them.

### artifacts.ts

- Requirement analysis
- Test strategy
- Urgent test items
- Test data
- Test scripts
- Code reviews
- Email drafts
- Plan and analyse
- Create tests
- Report and daily work
- Draft some in Test mode.
- Ask for test data in Test mode.
- Draft one in Plan mode.
- Ask for a Playwright script in Test mode.
- Paste a script in Test mode to review it.
- Paste a requirement in Plan mode.
- Ask for one in Plan mode.
- Say “urgent change” in Plan mode.
- Draft one in Note mode.
- Type “bug ticket” in the chat box.
- Bundled model
- Login happy path tests
- Today 10:12
- Draft test cases for the login page
- 1. Valid email and password signs in.\n2. Wrong password shows a clear error.\n3. Empty fields show required messages.\n4. Locked account shows the lock message.\n5. Session stays active after refresh.\n6. Logout ends the session.\n7. Expired session returns to sign-in.\n8. Remember-me keeps the user signed in.
- Password reset test cases
- Today 09:40
- Draft test cases for password reset
- 1. Reset link arrives within a minute.\n2. Expired link shows a clear message.\n3. New password must meet the rules.\n4. Old password stops working.\n5. Link works only once.
- Checkout error cases
- Draft negative test cases for checkout
- 1. Declined card shows a clear error.\n2. Empty cart blocks checkout.\n3. Price change during checkout is shown.\n4. Double-click on Pay charges once.
- Search filter cases
- Draft test cases for search filters
- 1. Filter by date range.\n2. Filter by status.\n3. Combined filters narrow results.\n4. Clear all resets the list.
- Release 2.4 test plan
- Draft a test plan for release 2.4
- Scope: sign-in, payments, reports.\nOut of scope: admin tools.\nEntry: build deployed to Test.\nExit: no open high-severity bugs.\nSchedule: 3 days.
- Payments regression plan
- Last week
- Draft a regression plan for payments
- Core flows first: pay, refund, retry.\nThen edge cases: declined, partial, duplicate.\nFinish with receipts and totals.
- icon-btn small
- icon-btn close
- Close panel
- Moved to Trash
- This can’t be undone.
- Delete forever
- Not found
- Edit content
- Saving…
- icon-btn art-act
-  danger
- Save as file
- Search title and content
- Newest first
- Name A–Z
- Items stay here until you delete them forever.
- lnk danger
- Empty Trash?
- Empty Trash
- muted art-empty
- Trash is empty.
- Nothing in Archive.
- Nothing saved yet. Save a reply with the Save icon.
- modal-body cat-body
- qc-input dlg-field
- btn primary
- Save to Artifacts
- btn ghost
- btn primary danger

### brain.ts (Change AI model dialog)

- Fast on any computer
- about 1 GB
- Good for most work
- about 2.5 GB
- Best quality
- Needs a stronger computer
- about 5 GB
-  warn
- btn 
- dlg bc-dlg
- In use
- bc-tag mu
- bc-tag good
- Change AI model
- Pick the AI model Qaebo uses to answer. Your chats and artifacts stay.
- This may run slower on this device. You can still use it.
- ${FREE_GB} GB free on D:
- dlg-actions bc-act
- btn primary
- Download and switch
- Fix Qaebo
- Qaebo downloads it again, then checks it.
- About ${left} minutes left
- If the connection drops, the download pauses and keeps its progress.
- dlg mt-dlg
- Qaebo runs one short test before it switches. This takes a few seconds.
- mt-bar ind
- This file is not on the known list
- Qaebo cannot confirm that 
-  is safe and complete. Only use a file from a source you trust.
- A damaged or changed model file can give wrong answers or stop working. Qaebo checks it with one short test before it uses it.
- Choose another file
- Use it anyway

### bug.ts

- Got it. I will ask a few quick questions so the ticket is ready for Jira. You can skip any of them.
- Writing the ticket…
- Copy ticket
- Saved to Artifacts › Bug tickets
- Not provided
- Attach before filing
- Screenshot or screen recording
- Console, network or server log
- Steps to reproduce
- Expected result
- Actual result
- Based on your answers.
- Some answers were skipped.
- Which platform?
- Frontend or backend?
- Which environment?
- UAT or Staging
- Which build or version?
- e.g. 2.4.1 build 318
- How severe is it?
- System down or data loss
- Main feature broken
- Feature works with a workaround
- Minor or cosmetic
- What priority?
- Fix now
- Fix this sprint
- Plan it
- When time allows
- What are the test steps?
- One step per line
- One step per line. Ctrl+Enter for Next.
- What did you expect?
- What should have happened
- What actually happened?
- What happened instead
- Steps to reproduce:
- Expected result:
- Actual result:
- Bug ticket
- btn primary

### chat.ts

- btn primary send
- icon-btn mic
- icon-btn plus
- Login page test cases
- Draft test cases for the login page
- Here are 8 test cases for the login page:\n\n1. Valid email and password signs in.\n2. Wrong password shows a clear error.
- Checkout urgent change
- 2 days ago
- Urgent change: payment retry logic
- I assumed you have about 3 hours. Must do: payment retry limit, duplicate charge check.
- Sprint 14 notes
- Last week
- Note: regression suite runs Friday
- Noted: regression suite runs Friday.
- icon-btn msg-icon
- row user
- row qaebo
- Draft test cases for this test items
- Urgent test items
- btn small 
- btn secondary small
- inline-msg error
- btn ghost small
- icon-btn close
- Add files
- muted mw-none
-  art-modal
- muted history-empty
- modal mw
-  solo
- [data-k], [aria-label]
- art-sort set-select
- Something needs fixing. Press Fix to continue.
- Qaebo restarted.
- Stop (Esc)
- Send (Enter)
- ${label} (Ctrl+Shift+M)
- Your shift is already running.
- btn ghost
- btn primary
- View tasks
- Change date
- Saved as a note.
- View note
- Open in Notepad
- Here are 3 extra edge cases I thought of while you were away.
- Draft login tests for the sign-in page
- Saved to Artifacts › ${cat}
- Already saved
- :hover, :focus-within
- dlg dlg-error
- modal dlg-box
- shiftend tip
- Impacted areas:
- Must do:
- Can defer:
- Not covered:

### focus.ts

- Focus shift
- Overtime, ${t}
- ${t} left of lunch
- ${t} left in your shift
-  done
- modal dlg-box
- btn ghost
- btn primary danger
- ${label} AM or PM
- mw-settings focus-pane

### help.ts

- Qaebo helps you test faster. It works on this computer, so nothing you type leaves it.
- Get started
- Pick a mode
- Open Menu, then Modes. Test, Plan and Note change what Qaebo writes.
- Type or speak
- Say what you need in your own words.
- Draft test cases for the login page
- Keep what you like
- Save an answer to Artifacts, or copy it.
- Test cases, test data and Playwright scripts.
- Write a Playwright script that signs in
- Urgent change: payment retry logic
- Notes, tasks and drafts to remember.
- Task: retest login lockout
- Things you can ask
- In Plan mode, say “urgent change”. Qaebo asks a few questions, then lists what to test first.
- Bug ticket
- Say “bug ticket”. Qaebo asks up to 9 questions. You can skip any of them.
- Questions from Qaebo
- Answer with a card button or type your answer in the chat box.
- Open a tool
- Ask for VS Code, Postman or Notepad and Qaebo opens it.
- Save and find
- Open Menu, then Artifacts to find what you saved.
- History and New chat
- History lists past chats. Press Ctrl+N to start a new one. Undo brings the old one back.
- Speak instead of typing
- Tap the mic, speak, then tap it again. Windows asks for microphone permission the first time. Speech is understood on this computer.
- Work-shift clock
- Menu, Focus. Set Time in, Lunch and Time out, then turn Focus on. Add up to 5 tasks. The chat stays hidden until you press Stop, then End focus shift.
- Notch mode and moving Qaebo
- Settings, Notch mode keeps Qaebo at the top of the screen. Click Qaebo to open or close it.
- Move Qaebo
- Hold and drag, or press Alt with an arrow key. Add Shift to go further. Not available in Notch mode.
- Keyboard shortcuts
- New line
- Switch mode
- Stop or close
- Your data stays on this computer
- Qaebo has no cloud AI and sends nothing you write. See what is stored and every connection Qaebo can make.
- lnk hp-link
- About privacy ›

### licences.ts

- In use
- Not downloaded
- Application shell
- MIT or Apache-2.0
- Application window and shell
- WebView2 Runtime
- Shows the Qaebo window
- Microsoft licence terms
- Showing the Qaebo window
- llama.cpp (llama-server)
- Runs the AI model on this computer
- Running the AI model
- Speech to text on this computer
- Apache-2.0
- Local database for chats, tasks and settings
- Public domain
- Saving chats, tasks and settings
- Rust libraries
- Core of the app (184 packages)
- see list
- MIT, Apache-2.0 and others
- Core of the app
- JavaScript libraries
- The Qaebo interface (12 packages)
- MIT and others
- The Qaebo interface
- Answering in Balanced
- Qwen2.5-Coder-1.5B-Instruct
- Answering in Quick
- Qwen3.5 9B
- Best quality
- Answering in Best quality
- SVG Repo icons
- Menu, mode, chat and action icons
- Varies by icon
- Icons across the app
- App and runtime
- AI models
- Icons and assets
- MIT License\n\nCopyright (c) ${who}\n\nPermission is hereby granted, free of charge, to any person obtaining a copy of this software and associated documentation files (the "Software"), to deal in the Software without restriction, including without limitation the rights to use, copy, modify, merge, publish, distribute, sublicense, and/or sell copies of the Software, and to permit persons to whom the Software is furnished to do so, subject to the following conditions:\n\nThe above copyright notice and this permission notice shall be included in all copies or substantial portions of the Software.\n\nTHE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY, FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM, OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE SOFTWARE.
- 2023-2024 The ggml authors
- icon-btn close
- Licences and third-party notices
- lnk lc-back
- All components
- Used for
- Licence text
- Search components and licences
- Licence groups
- nudge lc-hint
- No component matches “${query}”.

### main.ts

- New answer
- Hint waiting
- icon-btn small
- Developer panel
- Dev panel
- Mascot state
- btn secondary small
- Layout and events
- Answer finishes while closed
- Mic blocked
- Load sample recent chats
- Restart onboarding
- Clear all chats
- Restart and Repair
- : off
- Restart fails
- Repair needs you
- AI model file missing: off
- Focus shift
- Start shift
- Pretend it is 10:00
- Pretend it is 14:47
- Pretend it is 18:30
- Use the real clock
- Jump to Lunch
- Jump to Overtime
- 5 s before the end
- Onboarding screens

### maintenance.ts

- Installation files
- Checking files
- Checked 214 files
- AI models
- Checking Qwen3-4B-Instruct-2507
- Speech recognition
- Checking speech files
- Saved data
- Checking saved data
- mt-step ${state}
- Restarting Qaebo
- Your chats and files stay.
- mt-bar ind
- ${word} anyway? This stops the current answer. Your work shift keeps running. Your chats and files stay.
- ${word} anyway? Your work shift keeps running. Your chats and files stay.
- ${word} anyway? This stops the current answer. Your chats and files stay.
- Your work shift is running
- btn ghost
- btn primary
- dlg mt-dlg
- Repairing Qaebo
- Keep Qaebo open until this finishes.
- Repair never deletes your chats, notes, tasks or artifacts.
- Replaced one damaged file
- Rebuilt the search index
- Qwen3-4B-Instruct-2507 looks damaged.
- One thing needs you
- Repair finished
- No problems found
- Repair could not fix the AI model.
- Fixed 2 things. Everything else was fine.
- Everything is working as it should.
-  warn
- Your chats, notes, tasks and artifacts were not changed.

### notes.ts

- Retest plan for login
- Lockout after 5 tries, check the message, then the unlock mail.\n\nThen session refresh after 30 minutes idle.\n\nAsk the BA about the retry limit per device.
- Questions for the BA
- Is the retry limit per user or per device? What happens on the 4th failed payment?
- Staging data
- Refresh happens Thursdays. Ask before running destructive tests.
- Release 2.4.1 notes
- Build 318. Known issue: slow invoice export on large accounts.
- Untitled note
- Search notes
- muted tk-empty
- No notes yet. Select New note to start one.
- btn primary
- New note
- Notes are saved as files in D:\\Project Agent\\Qaebo\\data\\notes.
- Note title
- Note text
- Write your note
- Saving…
- Saved just now
- Open in Notepad
- btn ghost
- btn ghost danger-t
- Delete this note?
- It moves to Trash. You can undo right after.
- Note moved to Trash

### onboarding.ts

- Fast on any computer
- about 1 GB
- Recommended for your PC
- about 2.5 GB
- Best quality
- Needs a stronger PC
- about 5 GB
- 86 GB free
- 240 GB free
- Set up Qaebo
- Choose Qaebo setup
- Hi, I’m Qaebo.
- Choose Qaebo’s AI model
- Select a folder
- Choose a storage folder
- Qaebo’s setup is successful
- Adding your AI model file
- Getting the AI model
- Choose an AI model provider
- Bundled AI model
- Connect to an AI model provider
- I am your testing assistant for all your software testing needs.
- Everything stays on this computer.
- LM Studio
- ob-list plain
- ob-card compact
- Coming soon
- ob-badge good
- btn ghost small
- Qaebo keeps the AI model and your saved work here.
- Browse…
-  short
- btn ghost small ob-reset
- Use the default folder
- nudge warn
- Download progress
- ${got} of ${total} GB · 95 MB/s · about ${left} s left
- progress indeterminate
- Checking the file…
- Checking that the AI model works…
- Saved in 
- btn primary ob-btn
- btn secondary
- btn ghost small ob-link
- I already have a file…
- Add file
- Meet Qaebo

### privacy.ts

- Runs on this computer
- Speech recognition
- Cloud services
- None used
- Analytics and crash reports
- Your files
- D:\\Project Agent\\Qaebo\\data · 1.4 GB
- Private by construction.
- Qaebo has no cloud AI. The model and speech recognition run here, so there is nothing to send.
- You decide what is saved.
- Answers are kept only when you save them. Chats stay in History until you delete them.
- Plain logs.
- Logs hold error codes only. They never contain what you typed or said.
- Your data
- Stored in
- Leaves this computer
- Kept until
- Chats and messages
- You delete the folder
- Artifacts you save
- You empty Trash
- Notes and tasks
- Notes\\ and db
- You delete them
- AI and speech models
- Logs (error codes only)
- Folder: D:\\Project Agent\\Qaebo\\data. Settings, Storage shows the size of each part.
- What is sent
- Model download
- Setup, or when you pick another AI model
- A request for the model file. No personal data.
- Vendor pages
- When you click Open official website
- Your browser opens the official website of the software. Qaebo sends nothing.
- AI engine and speech
- Stays on this computer. Loopback only.
- Check it yourself
- Turn off Wi-Fi or block Qaebo in Windows Firewall.
- Ask Qaebo anything.
- It still answers. That shows nothing needs the internet.
- Your controls
- I want to
- See what Qaebo saved
- Menu, Artifacts. Settings, Storage shows the size.
- Remove an artifact
- Menu, Artifacts, open it, then Delete. It waits in Trash.
- Empty Trash for good
- Menu, Trash, then Empty Trash. This cannot be undone.
- Find the Qaebo folder
- Settings, Storage shows where it is.
- Remove everything Qaebo saved
- Close Qaebo, then delete the Qaebo folder (D:\\Project Agent\\Qaebo\\data).
- nudge pv-note
- The information you enter into Qaebo remains yours. You may remove it at any time, and Qaebo will not keep anything you have chosen to delete.
- Qaebo 0.1.0 · Privacy summary updated 10 Dec 2026
- icon-btn close
- Everything stays on this computer
- Nothing you type, say or save is sent anywhere.
- Privacy topics

### tasks.ts

- Retest login lockout
- Send test summary to the team
- Review payment retry change
- Update regression checklist
- Ask about staging data refresh
- Write checkout test cases
- Update sprint 14 test plan
- Check cookie banner copy
- Retest password reset email
- Sort old bug tickets
- Due date
- Due date: 
- No date
- Task moved to Trash
-  done
-  late
- Change date
- Task archived
- btn ghost danger-t
- btn ghost
- btn secondary
- btn primary
- This week
- muted tk-empty
- No open tasks. Add one above.
- Nothing done yet.
- tk-row ar
- tk-mo restore
- No archived tasks.

### urgent.ts

- How much time do you have?
- 1 hour
- 3 hours
- 1 day
- What does the change touch?
- Is this going out today?
- Not sure
- Got it. I have 3 quick questions. You can skip any of them.
- Ranking risks…
- Must do
- Can defer
- Impacted areas
- Time-boxed plan
- Not covered
- Draft test cases for this test items
- Saved to Urgent test items
- Core path. A failure blocks users.
- Common path. A failure is noticeable.
- Rarely used. A failure is minor.
- Sign in with a valid account
- Wrong password shows a clear error
- Session stays active after refresh
- Locked account shows the lock message
- Remember-me keeps the user signed in
- Logout ends the session
- Pay with a valid card
- No duplicate charge after a retry
- Declined card shows a clear error
- Receipt shows the right total
- Refund keeps the order status correct
- Currency formatting on the summary
- Existing records still open after the change
- New records save every required field
- Edit and save keeps old values
- Export matches what is on screen
- Empty and very long values
- Search still finds changed records
- The main flow works start to finish
- The changed screen shows correct data
- Related screens still work
- Error messages still make sense
- Layout on a small window
- Keyboard-only use
- Sign-in and sign-out
- Session handling
- Account lock
- Checkout and payment
- Receipts and refunds
- Order status
- Saving and editing records
- The changed screen
- Screens that use the same data
- You did not say how much time you have, so I assumed about 3 hours.
- You did not say what the change touches, so I used the main flow.
- The change goes out today.
- The release date is not fixed, so I ranked by risk only.
- The change is already built and in a test build.
- Write up results and tell the team
- the main flow
- a day
- about 3 hours
- A change to ${areaLabel} with ${timeLabel} to test. The must-do checks take about ${mustMins} min and fit the time.
- Urgent-change analysis
- Going out today
- Based on my assumptions
- Performance and load.
- Accessibility.
- Areas the change does not touch.
- risk ${r}
- btn primary
- qc-row qc-other
- Type your answer
- Other: type your answer

## 5. Added 16 Dec 2026: folder safety (FR-12, owner approved)

| Where | Text |
|---|---|
| Cloud-synced folder | OneDrive may upload files in this folder. (service name varies). Buttons: Back, Choose another folder, Continue |
| System folder | Qaebo can not use this folder. Windows folders are not allowed. |
| Read-only | Qaebo can not save here. This folder is read-only. |
| Reserved or invalid name | Qaebo can not use this name. Choose another folder name. |
