# Keys and controls

Two things that every coding agent needs for [steps](steps.md): how a key is written, and what the kinds of controls in a look mean.

```json
{"do": "key", "control": 5, "keys": "main+shift+t"}
```

| | Mac | Windows |
|---|---|---|
| `main` | Command | Control |
| `alt` | Option | Alt |
| `other` | Control | The Windows key |
| `shift` | Shift | Shift |

With these four names, most shortcuts are written the same on both systems: `main+c` copies on a Mac and on Windows.

## How keys are written

Zero to four held keys, then exactly one key, with `+` between them and no spaces.

| Rule | Example |
|---|---|
| Upper and lower case do not matter | `Main+Shift+T` is `main+shift+t` |
| The order of the held keys does not matter | `shift+main+t` is the same |
| Each held key only once | `main+main+t` is refused |
| The plus sign itself | `main++` |
| One step presses one combination | For two, send two steps |

**All keys that can stand at the end:**

| Name | |
|---|---|
| Any one visible character | `a`, `7`, `/`, `?`, `é`. It is looked up on the keyboard layout that the person uses |
| `return` | The key Enter of Windows as well |
| `tab`, `space`, `escape` | |
| `backspace` | Deletes to the left. On a Mac it is the key that says delete, above Return |
| `delete` | Deletes to the right |
| `up`, `down`, `left`, `right` | |
| `home`, `end`, `page up`, `page down` | With a space in the last two |
| `f1` to `f12` | |

**Not understood:** `command`, `cmd`, `ctrl`, `control`, `option`, `win`, `enter`, `esc`, `del`, `pageup`, `plus`, `f13` and every
other name. The step is then refused with the whole list: `Nothing was done. Step 1 does not fit the description of this tool.` A
wrong key could delete or send something, so openctrl does not guess.

### Where the key goes

- To the control of the step. openctrl gives it the focus first and checks it again right before the key.
- `return`, `tab` and `escape` also work if nothing has the focus, such as `escape` for an open menu.
- If the control cannot have the focus: `“Save” cannot have the keyboard. “Message” has it. Name that one instead.`
- `This keyboard does not have this key.` means that the layout in use has no such character. Use a menu or a button. On a Mac some
  layouts give a character only in shortcuts, and there it works.

### `key` or `type`

| You want to | Use |
|---|---|
| Write text into a field | [`type`](steps.md#type) or [`set_value`](steps.md#set_value). They work with every letter, also if the keyboard does not have it |
| Go on to the next field, or send | `key` with `tab` or `return` |
| Use a shortcut | `key` |
| Choose something from the menu bar | [`menu`](steps.md#menu). It is surer than a shortcut |

## Which keys openctrl asks about

openctrl judges a key by what it sets off, not by its name. The tables below say which keys do nothing that counts, and with
which words openctrl calls the others. Whether it asks depends on the [mode](../guide/safety.md#yolo-mode-and-safe-mode):

- **In YOLO mode** it asks about none. A coding agent's key is pressed at once. For the person's own requests, a key that does
  something they did not ask for is left out.
- **In safe mode** it asks only if the key sends, pays, deletes or changes access, such as `main+shift+backspace`. A single letter, a
  shortcut that openctrl does not know, and locking the screen go without a question.

### Pressed without a question

In an app whose menus are in English, and outside of dialogs:

| Keys | |
|---|---|
| `tab`, `escape`, the arrows, `home`, `end`, `page up`, `page down` | Also with `shift`. Not on a slider, a pop-up button or a radio button that would change something that has to be asked about |
| `backspace`, `delete` | In a field |
| `main+` `c` `x` `a` `z` `y` | Copy, cut, all, undo, again |
| `main+` `f` `g` `s` `p` `n` `t` `r` `l` `h` `m` `,` | |
| `main+` `b` `i` `u` | |
| `main+` `0` to `9`, `+`, `=`, `-` | |
| `main+` `[` `]` `` ` `` `tab` `space` `up` `left` `right` `home` `end` | |
| `main+shift+` `z` `g` `t` `[` `]` `tab` | |
| `other+tab`, `other+shift+tab` | |
| `alt+` `up` `down` `left` `right` | |
| `f5` | |
| Windows also: `f2`, `f6`, `f11`, `alt+d`, `main+shift+n`, `main+shift+s`, `other+shift+left`, `other+shift+right` | |
| Windows itself: `main+escape`, `other+` `a` `b` `d` `e` `i` `t` | Start, quick settings, tray, desktop, files, settings, taskbar |
| Digits and `+ - * / = . ,` | Outside of fields, but not in a browser or a dialog |

If openctrl knows which menu item a shortcut belongs to, it judges that item. So on a Mac `main+shift+d` in a mail app is judged
like “Send”, and a harmless item passes also if its shortcut is not in this table.

### Judged by what they do

| Keys | Judged like |
|---|---|
| `return` | The button that it presses, or sending in the field for a message |
| `main+return`, `other+return` | Sending, in a field for a message or a longer text |
| `alt+s` on Windows | Sending, where a message is written |
| `space` | Pressing the control. In a field, typing |
| `main+v`, `main+shift+v`, `main+alt+shift+v` | Pasting |
| `main+w`, `main+shift+w`, `main+q`, `alt+f4` | Closing: `Close without saving?` can come |
| `main+o`, `main+down` | Opening what is selected. In safe mode a program is asked about |
| `backspace`, `delete` outside of a field | `Delete “X”?` or `Delete what is selected here?` |
| `main+shift+backspace`, `main+shift+delete` | Emptying the Trash |
| `main+d` in the File Explorer | Deleting |
| `main+alt+v` in the Finder | `Move what you copied to “X”?` |
| `main+-` in an app for spreadsheets | `Delete what is selected here?`, because it deletes cells there |

### Never taken for harmless

| Keys | What openctrl calls it |
|---|---|
| `main+shift+q` | `Log out?` |
| `main+alt+shift+q` | `Log out now?` |
| `main+other+q`, `other+l` | `Lock the screen?` |
| `main+alt+escape` | `Force quit an app?` |
| `main+alt+shift+escape` | `Force quit this app?` |
| `main+alt+delete` | `Open the security screen?` On Windows it does not work even after a yes: `Windows takes these keys only from a real keyboard.` |
| A single letter outside of a field | `Press x?`. On many sites it is a shortcut |
| `main+f` in one mail app on Windows | `Press Control + F?`, because there it begins to forward the mail |
| Every other shortcut | `Press Command + Shift + D?`, with `openctrl does not know what these keys do here.` |
| Every shortcut in a dialog but `main+` `c` `x` `v` `a` `z` and `main+shift+z` | The same. On a Mac also `main+shift+g` passes there |
| Every shortcut in an app that is not in English | `Press “Command + D”?`, with `openctrl only understands English for certain.` |

In the questions, the keys have the names of the system: `Control + Option + Shift + Command + X` on a Mac,
`Windows + Alt + Shift + Control + X` on Windows.

### Never pressed

| Keys | Why |
|---|---|
| In a browser: `f12`, `main+alt+` `i` `j` `c` `u` `k`, `main+shift+` `i` `j` `c` `k`, `shift+f5`, `shift+f7` | For a coding agent only. They open the console: `openctrl does not type or press anything where commands are run.` |
| In a code editor: ``other+` `` | For a coding agent only. It opens the terminal |
| On Windows: `other+r` | For a coding agent only. It opens the window that runs commands |
| Everything in a terminal | For a coding agent only, the same reason. For a person: [Terminals](../guide/safety.md#terminals) |
| `main+c`, `main+x` in a password field | `openctrl does not read passwords.` |
| On a chart: a single capital letter, such as `shift+b` | `On a chart, a capital letter alone can place an order. …` |

## Useful keys on each system

Most of these are what openctrl tells its own AI about the two systems. An app can differ.

| You want to | Mac | Windows |
|---|---|---|
| Begin or end of a line | `main+left`, `main+right` | `home`, `end` |
| Begin or end of the text | `main+up`, `main+down` | `main+home`, `main+end` |
| One word further | `alt+left`, `alt+right` | `main+left`, `main+right` |
| Again, after undo | `main+shift+z` | `main+y` |
| Context menu | [`right_click`](steps.md#right_click) | [`right_click`](steps.md#right_click). `shift+f10` asks first |
| New line in a chat without sending | `shift+return` | `shift+return` |
| **Files** | **Finder** | **File Explorer** |
| Open what is selected | `main+down` | `return` |
| Go to the folder above | `main+up` | `alt+up` |
| Back | | `alt+left` |
| Go to a folder by its path | `main+shift+g` | Nothing may be typed into the address field there |
| Rename | `return` | `f2` |
| New folder | `main+shift+n` | `main+shift+n` |
| Preview | `space` | |
| Size and other details | `main+i` | `alt+return` |
| Into the Trash or the Recycle Bin | `main+backspace` | `delete` |
| Move files | `main+c`, then `main+alt+v` in the new folder | `main+x`, then `main+v` in the new folder |
| **Browser** | | |
| New tab, address field, load again | `main+t`, `main+l`, `main+r` | `main+t`, `main+l`, `f5` |
| Back | `main+left` | `alt+left` |
| Open the tab again that was closed | `main+shift+t` | `main+shift+t` |

---

## Kinds of controls

The word behind the number in a [look](steps.md#a-look-at-the-screen) is the kind. There are 22 of them, with the same words on all
systems.

| Kind | What it is | What to do with it | What can stand behind `=` |
|---|---|---|---|
| `button` | A button. Also a small triangle that opens something, and an icon in the Dock | `press` | Mostly nothing. `"selected"`, or the second line of a wide row that is one button |
| `link` | A link | `press` | |
| `menu item` | An entry of a menu, or a menu in the menu bar | `press`, or `menu` with its path | `"selected"` if the app says so |
| `checkbox` | | `press` turns it over, `set_value` with `on` or `off` sets it | `"on"`, `"off"`, `"mixed"` |
| `switch` | | The same | `"on"`, `"off"`, `"mixed"` |
| `radio button` | One of several choices | `press`, or `set_value` with `on` | `"on"`, `"off"` |
| `tab` | A tab of a window or a page | The same | `"on"`, `"off"` |
| `pop-up button` | A button that opens a list of choices | `press`, then `press` on the entry. `set_value` does not work | What is chosen now |
| `slider` | Also a small field with arrows up and down for a number | `set_value` with a number | The number, at most three places after the point |
| `text field` | One line. Also search fields, dates, and lists that one can write in | `set_value`, `type`, `key` | What is in it |
| `text area` | Several lines | `type`, `set_value`, `replace_text`, `select_text`, `read_text` | What is in it, up to 500 letters, in one line |
| `password field` | Also a field that is only called password, passcode or passphrase | `set_value` or `type`. It is never read | Never anything |
| `list` | Also a tree | `scroll`, `read_text`. Press its rows | |
| `table` | | The same | |
| `row` | An entry of a list or a table | `press` selects, `double_click` opens, `right_click` | `"selected"` |
| `cell` | One cell of a table. In a sheet it is called `B2` | `press`, `double_click`. In a sheet `type` | What is in it, or `"selected"` |
| `heading` | | Read it | |
| `text` | | Read it | |
| `image` | | `press`, `double_click`, if it does something | |
| `dialog` | A question of an app on top of its window | Work with what is in it | |
| `group` | A part of a window, a bar, or a whole page | `read_text`, `scroll`, and `draw` if it says so | |
| `control` | Anything else | Try what its name says | |

- **Most things that can be selected in a list** are rows, cells, images, groups, texts or fields. A press selects them.
- **A window, a page, a dialog or a bar** cannot be pressed as a whole: `This is a whole window, page or bar. A click would hit
  whatever lies in its middle. Choose something in it.`
- **The buttons in the corner of a window** are called `Close window`, `Minimize window` and `Zoom window` on both systems.
- **A cell of a sheet that is selected** stands in the line `Selected cells:` above the controls.

### Where the kinds come from

An app tells the system what its controls are, and openctrl takes it from there. If an app says it wrong or not at all, the look
is wrong or empty, too.

| Kind | On a Mac, the system calls it | On Windows, the system calls it |
|---|---|---|
| `button` | Button, disclosure triangle, Dock item | Button, split button |
| `pop-up button` | Pop-up button, menu button | Combo box that one cannot write in, also on a web page, a button that only opens something |
| `slider` | Slider, incrementor | Slider, spinner |
| `text field` | Text field, combo box, search, date and time field | Edit, combo box that one can write in, a field for a date or a time on a web page |
| `text area` | Text area | Edit with several lines, a document that one can write in |
| `switch` | Switch | A button that is marked as a switch |
| `list` | List, outline | List, tree |
| `row` | Row, and what lies directly in a list or a table | List item, tree item, data item |
| `table` | Table, grid | Table, data grid, calendar |
| `cell` | Cell | The head of a column, and the cells of a sheet. Other cells come as `row` or `text` |
| `heading` | Heading | Text that is marked as a heading |
| `dialog` | Sheet, popover, dialog, alert | Dialog |
| `group` | Group, window, scroll area, split group, tab group, radio group, menu, toolbar, page, form | Group, pane, window, tab bar, menu bar, status bar, title bar, menu, toolbar, page |

## States

They stand behind the control, in this order. Each one is there only if it is true.

| Words | What it means for you |
|---|---|
| `several lines, shown here as one: read_text gives them` | Use `read_text` before you change it, and `replace_text` to change it |
| `ends with an empty line` | What you type begins on that line |
| `in row "…"` | Tells apart ten buttons that are all called `Delete` |
| `under "…"` | The heading above. Only if name and row are not enough |
| `an advertisement` | The page itself marks it so. Normally leave it alone |
| `hint "…"` | Other words of the app for it, such as the form of a date |
| `can be drawn in, 640 by 480 points` | An area for [`draw`](steps.md#draw) |
| `has the focus` | Keys go there |
| `with the caret at the start of its text` | `type` would write before what is there. Press the control first, then the caret goes to the end |
| `cannot be used now` | It is switched off. Something else has to be done first |
| `goes on below`, `goes on above`, `goes on above and below` | Not all of it is in view |
| `looks the same as [4]` | Nothing tells the two apart. Look at what stands around them |

## Why something is missing in the look

| What you see | Why, and what helps |
|---|---|
| `The list was cut here. There are more controls.` | More than 150. `scroll`, or open the right part first |
| Only a menu | A menu is open, and then nothing else is shown. Press `escape` |
| `Controls: none`, or only a few | The app tells the system nothing about them, as with games, drawings and some players. A coding agent cannot work there, because it gets no picture |
| The right control is not there | It is out of view, or it comes only under the pointer: `hover` |
| No window at all | See [When the window is not shown](steps.md#when-the-window-is-not-shown) |

## Where to go on

- [Steps](steps.md): every step with an example
- [Tools](tools.md): the three tools of the MCP server
- [The safety rules](../developers/safety-rules.md): how a question comes about
