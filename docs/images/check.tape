# Records check.gif with vhs 2.0.0. README.md beside this file says how.
Output check.gif

Set Shell bash
Set FontFamily "JetBrains Mono"
Set FontSize 27
Set Width 1600
Set Height 860
Set Padding 32
Set WindowBar Colorful
Set Framerate 12
Set TypingSpeed 55ms
Set CursorBlink false
Set Theme { "name": "GitHub Dark Default", "black": "#484f58", "red": "#ff7b72", "green": "#3fb950", "yellow": "#d29922", "blue": "#58a6ff", "magenta": "#bc8cff", "cyan": "#39c5cf", "white": "#b1bac4", "brightBlack": "#6e7681", "brightRed": "#ffa198", "brightGreen": "#56d364", "brightYellow": "#e3b341", "brightBlue": "#79c0ff", "brightMagenta": "#d2a8ff", "brightCyan": "#56d4dd", "brightWhite": "#ffffff", "background": "#0d1117", "foreground": "#e6edf3", "selection": "#264f78", "cursor": "#e6edf3" }

Type "cargo nextest run"
Enter
Wait+Screen@60s /Summary/
Sleep 1200ms

Type "dod check"
Enter
Sleep 1500ms
# dod works for up to 20 seconds here.
Hide
Wait+Screen@180s /q quits/
Show
Sleep 2500ms

Enter
Sleep 3500ms
Escape
Sleep 400ms
Type "q"
Sleep 4500ms
