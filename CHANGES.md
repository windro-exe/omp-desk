# Changes

The release script puts the list of a version into the update page of both apps.

## 0.7.11 (30 December 2026)

- On the phone the model sheet stays inside the screen: the list scrolls in its own box, and the model's facts are no longer shown there.
- On the phone a paste button beside the attach button puts what you copied into the message box. The app itself is installed anew once for this, so Android asks you to install it.

## 0.7.10 (28 December 2026)

- When omp's update to its todo list does not go through, the chat says so quietly in grey, "list not changed", and no longer shows it as a failure. Open it to read the full message.
- On the computer that message is no longer cut off at the right.

## 0.7.9 (28 December 2026)

- What a worker reports in vibe mode reads as text again. Long reports no longer show the raw message with every tool call.
- Beside the worker's name you see how long it took and in how many steps. A worker that failed says why.
- A long report shows its start, with Show all for the rest.
- A block of code that holds other blocks stays in one piece, in every reply.

## 0.7.8 (28 December 2026)

- /omfg opens a window: say roughly what omp keeps doing wrong, watch it write the full rule, and save or change it right there. In the menu it is now called "Write a rule".
- "/omfg stop greeting me" starts at once, also from the start screen.
- Close the window whenever you like: the rule waits in a strip above the message box, with Open to go back.
- /tan and /schedule on their own open their windows too.
- On the phone, a plugin's window no longer flashes after you remove the plugin.

## 0.7.7 (28 December 2026)

- A plugin store: Browse has the plugins of your marketplaces, those on npm made for omp or for Pi, and more marketplaces from GitHub, all with one search.
- Press a marketplace, or Browse beside it, to see everything it has.
- Before you install, a plugin shows its skills, commands, agents and servers, who made it, how many use it, and the command to copy.
- One box installs from anywhere: a link, a name, a folder, or a line copied from a README.
- omp starts again by itself after you change a plugin or a skill. Sessions that work, wait for your answer or are in a mode do so once they are free.
- An installed plugin lists only its own skills, and a command that opens a page no longer stays in the message box on the phone.

## 0.7.6 (28 December 2026)

- omp's commands open as views with their buttons, on the computer and the phone: /mcp, /ssh, /session, /jobs, /tools, /dirs, /memory, /modelpreset, /sampling, /security and /changelog. Add, test, switch and remove MCP servers, stop background jobs, rename a session. What removes or deletes asks a second time.
- Typing /model, /context, /usage, /todo, /advisor and the like opens the screen the app has for it. With more words behind it, a command still goes to omp and the answer stands in the chat.
- What a command prints keeps its lines. More than 40 of them start folded.
- Lists in a worker's report keep their shape on the phone.

## 0.7.5 (27 December 2026)

- The arrow beside a project folds all of it, a session that is open too. One that waits for your answer stays on top. A new session opens its project again.
- On the computer a session can be hidden: right-click it, or press its three dots. Hidden ones stand at the end of the list, are found by searching, and can be brought back.

## 0.7.4 (27 December 2026)

- A new version shows up by itself within about five minutes while the app is open, and says so. On the computer it comes as a Windows notification when omp desk is not in front.
- The window no longer hangs over the edges of a small or much enlarged screen: it opens full there, and the button for it fills the screen exactly.
- The message about another session stands under the title instead of at the edge of the window.
- Thoughts stay inside their grey box, on the computer and the phone. The box opens by itself while omp thinks and shows the newest lines, press them to read all of it. Closed, its line shows the sentence omp has got to. It folds when omp answers, but not while you read further up.
- On the phone, a new message no longer pulls you to the end while you read further up.

## 0.7.3 (27 December 2026)

- A picture you paste, drop or attach stands in your text, where you put it, as a small chip with the picture on it. You can write before, between and after pictures, as in omp's terminal, and omp learns which one you mean.
- Pressing the chip shows the picture large. Only its cross, or deleting it like a letter, takes it out.
- Messages you take back to edit keep their pictures.
- Your own agents, on the computer: write one with its own instructions, and if you like its own model, effort, tools, skills and commands it may not run. Choose it on the start screen or under Modes, on the phone too; in the terminal it is /agent. It takes the place of omp's own role.

## 0.7.2 (27 December 2026)

- Reload the app with Ctrl+R, the new button at the foot of the sidebar, or the command menu. It comes back to your session with the message you were typing. When omp is working, it asks first, and omp then goes on where it was.
- "Reload this session" in a session's menu starts omp anew in that session alone.
- The command menu (Ctrl+K) is in groups, with what you used last on top. Typing finds your sessions, projects and settings too. On the phone it has its own button at the foot of the session list.
- omp names a session after your first message, as it does in its terminal. The model for quick jobs writes the name, or the session's own model when you have not chosen one.
- A new line after "1. something" starts with "2.". A new line on an empty number ends the list.
- A copy of a session whose original you left as it was shares one row with it, so the same conversation no longer stands there twice. Once both go on, they are two rows.
- The button of a maximized window shows that it restores the window.

## 0.7.1 (27 December 2026)

- A conversation you went back in no longer disappears. "Edit from here" goes on in a new file, and the sidebar showed only the old one after a restart. Now each conversation is one row that opens its newest version, and "Earlier versions" in its menu lists the others.
- Deleting a conversation says how many versions it has and puts all of them into the Recycle Bin.
- The task omp writes for a helper stands folded in the same block as thoughts and other steps, no longer as loose text in the chat.
- A thought you opened stays open while omp goes on, and shows its first line once.
- When omp stops in the middle of a thought, it no longer says "Thinking" forever. A phone that lost its connection meanwhile no longer shows a message twice.
- Long thoughts take less work to draw.

## 0.7.0 (27 December 2026)

- New: `omp-desk-server` runs omp on a Linux server or VPS without a screen, controlled with commands: start, stop, restart, status, pair, phones, forget, logs, update, and a service that starts with the computer. The omp app on your phone or a browser connects to it. The guide is in the project under docs/server.md.
- Notifications on the computer now say more: the start of omp's answer, the project, and how long it took. You can approve or deny a short command, and pick a short answer, right in the notification.
- Notifications and the messages in the app have dotted signs, so you see at once whether something is done, went wrong or waits for you.
- Addresses of websites are links now, also where a model writes them as code.
- The todos over the message box show the step omp works on: its part of the moon glows, and it says "Step 1 of 4". They also stand in the middle now.

## 0.6.8 (27 December 2026)

- omp desk now keeps a log of what happens: starts and ends, sessions, phones that connect, errors of omp and of models, and updates. You find it in the settings, under Logs, on the computer and on the phone.
- After a crash, the next start tells you what broke and where, and a click opens the log. This also covers faults outside the app, such as in a graphics driver.
- "Copy report" puts the log and the versions on the clipboard, to send along with a problem.
- The log names folders, versions and errors. Your messages, the contents of files, and keys are never in it. It stays on your computer and takes 8 MB at most.

## 0.6.7 (27 December 2026)

- A line that holds a single step opens straight to its text. It used to show the same row a second time, which took another click.

## 0.6.6 (27 December 2026)

- A thought the model sent without any words no longer leaves an empty "Thought" row. To get the words, turn off "Omit Thinking summaries" in the settings, under Model.

## 0.6.5 (27 December 2026)

- What omp did now stands in one line under the words it belongs to, with a dotted sign for each kind of work. Failed steps are red even while it is closed. Click it to see every step.
- What omp says on the way is quieter, and its final answer stands out.
- Work goes on by itself after an update or a crash, and the session you were in comes back. Quit the app yourself and it stays stopped. This starts with the update after this one.
- Shift and Enter makes a new line in the message box on the computer. It used to send the message.
- On the phone, a message's box is only as wide as its text, and the model's name and the context number above the box are no longer cut off with dots.
- On the phone, warnings in a chat stand in one line again.

## 0.6.4 (26 December 2026)

- Replies are easier to read, on the computer and on the phone: larger text, more room, clear headings, blue bullets and numbers, calmer tables.
- Results in a table carry a dotted tick or cross, and omp's π stands beside a question it is waiting on.
- A new session is named by your first message right away. It no longer sits in the list as "Untitled".
- The phone window tests your own address when it opens. If nothing answers there, it says so and shows no code to scan.
- On the phone, the "Connection lost" message is short and stays in one piece.
- The sidebar is calmer: New session and the session you are in are plain plates, without the dotted fade.

## 0.6.3 (26 December 2026)

- Files and folders you name with @ stand out in your messages, on the computer and on the phone.
- Vibe has its place on the right: under the open panel, or beside the chat, which moves over for it. The second "vibe, Leave" line is gone.
- A chat that comes back shorter when omp starts no longer leaves you looking at an empty page.

## 0.6.2 (26 December 2026)

- On the computer the mouse wheel glides: the page speeds up, runs on and comes to rest, and the chat follows new text the same way.
- Opening "3 steps" while omp is working no longer makes the chat jump. The row you press stays where it is.
- The paperclip opens the file window of Windows, for files and pictures or for a folder. Links go straight into the message.
- Tab completes the text and no longer jumps to the buttons while something is written.
- Todos: no dotted line through finished ones, and a finished list is gone with your next message.
- Projects have a folder as their sign, so they no longer look like a session at work, and nothing is drawn behind the sessions any more.
- The phone window also lists phones that run an older version of omp.
- Scroll bars are thin and stay inside their cards.

## 0.6.1 (26 December 2026)

- Phone: long descriptions of skills and plugins no longer run over the card beside them.
- On the computer, Chinese, Japanese and Korean text shows as letters instead of empty boxes.

## 0.6.0 (26 December 2026)

- The phone tells you when omp is done, asks something or stopped with an error, also while the app is closed. Switch it on in Settings, Notifications. It needs the app itself anew, so Android asks you to install it.
- Press a notification to go to its session. Short commands can be approved once or denied right in it.
- The phone stays quiet while you are using omp desk on the computer.
- On the computer, notifications follow the switches in the settings, open their session when pressed, and also come for sessions you are not looking at.
- "Finished" now shows for every reply. It was missing after normal messages.
- The phone window on the computer lists your phones, each with "Forget". Every phone has a key of its own now, so forgetting one leaves the others connected.
- The phone window also has the newest Android app as a code, a link and a download.
- Minimising the window on the start screen no longer closes the app.

## 0.5.0 (26 December 2026)

- On the computer the chat is a little wider and its text a little smaller, and replies now fill the width you choose.
- Words in a table stay in one piece when the window is narrow.
- Right click works everywhere: selected text, replies, your own messages, code, commands and steps, images, text fields, sessions, and the empty part of a chat. The arrow keys, Enter and Escape work in these menus.
- Right click on a project: a new session there, its instructions, its folder, a terminal, its path.
- Phone: hold a finger on a message, code, command, image, session or project for the same menu. "Select text" in it lets you select by letters.
- Quote a reply, or only the selected words, in your next message.
- Images can be copied and saved, and on the computer pasted into a message.
- Fixed on the computer: copy and paste now work with other programs. Before, they only worked inside the app.
- Fixed on the computer: selected text could not be read.
- Fixed on the phone: words in tables are no longer broken in the middle.

## 0.4.0 (26 December 2026)

- Settings, Instructions: read and change AGENTS.md, APPEND_SYSTEM.md, RULES.md and the other files omp takes its instructions from, your own and those of a project.
- Make a new folder right where you choose one for a session.
- On the phone, the pull to the right opens the sessions from the start screen too.
- The phone says so when the app on the computer is too old for something.

## 0.3.0 (26 December 2026)

- The app for Windows installs itself: into your own folder, without an administrator, and out again from the settings of Windows.
- omp is not there yet? The first steps get it from its makers, help you sign in to a provider, and connect your phone.
- Download files on the phone: tap a path in a conversation, then Download. The app itself is installed anew once for this.
- The window follows the hand at once when you move it, and can be held anywhere along its top.
- On the phone, a pull to the right in a conversation opens the list of sessions.
- On the phone, the message box stays at the bottom when a conversation is short.
- Signing in to the first provider works on a computer where omp has no model yet.

## 0.2.0 (26 December 2026)

- Both apps look for new versions at GitHub and update themselves, from a page of their own in the settings.
- Delete a session from its menu, on the computer and on the phone. It goes to the Recycle Bin.
- The app for Windows is now written in Rust all the way, without a browser inside.
- On the phone, notes from the advisor and the helpers sit in a margin that you pull in from the right.
- The conversation stays where you read while omp works, and a button takes you back to the end.
