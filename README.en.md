<div align="center">

<img src="docs/icon.png" width="78" alt="">

# Pinshot

**Attach a comment to the exact pixel you mean.**

Windows x64 · Rust · MIT · Russian-language app

[Windows installer](https://github.com/Vorand3Dart/Pinshot/releases/latest/download/Pinshot-x64.msi) · [Portable ZIP](https://github.com/Vorand3Dart/Pinshot/releases/latest/download/Pinshot-x64.zip) · [Try a callout](https://vorand3dart.github.io/Pinshot/?lang=en) · [Русский](README.md)

![Pinshot editor with two anchored notes](docs/editor.png)

</div>

## Capture and annotate

Press **Print Screen**, drag a rectangle, and click a detail. Type a note and press **Enter**. While typing, drag the number to move the note. Afterward you can move the pin and the text independently. Click the text to edit it.

- **Ctrl + C** copies the annotated image. **Ctrl + Shift + C** copies the numbered comments with coordinates in pixels and percentages. Both commands close the overlay.
- For both files in one step, select **… → Сохранить PNG и Markdown**.
- Drag the dimensions label to move the crop. Drag its border to resize. Press **C** and drag to start a new one. Dragging empty space in pointer or pin mode keeps the crop fixed.
- **P** places a pin. **V** selects an object. **A** draws an arrow. **L** draws a line. **X** covers an area. **F1** shows the key map.
- Use the wheel to zoom and the middle mouse button to pan. Hold the pointer at an edge while drawing an arrow or line to scroll.
- **Ctrl + S** saves a PNG. **Ctrl + Shift + S** opens Save As.

## Install and configure

Run the MSI, or extract the ZIP and start `Pinshot.exe`. The installer creates a shortcut inside `%LOCALAPPDATA%\Programs\Pinshot` only. Quit the tray app before updating. The binaries are unsigned. [Release notes and SHA-256 checksums](https://github.com/Vorand3Dart/Pinshot/releases/latest).

Right-click the tray icon and choose **Настройки**. Check **Запускать при входе в Windows** and click **Сохранить** to enable startup. It's off by default on a fresh install. Settings also control your save folder, launch notification, inline text and edge scrolling.

If another app owns Print Screen, try **Ctrl + Shift + 2** or click the tray icon.

## Customize shortcuts

Right-click the tray icon and choose **Горячие клавиши…**. Double-click an action, press the new shortcut, then choose **Сохранить** to apply it immediately. You can also pick a key from the dropdown and check **Ctrl**, **Alt** or **Shift**. This works for Print Screen even when Windows intercepts it.

The first two entries capture the screen system-wide. The rest apply in the editor. **Убрать** clears a shortcut, **Вернуть исходное** restores one default and **Сбросить все** restores all defaults. Esc, Enter, Shift+Enter, the space bar and arrow keys keep their original functions.

## Sharing and privacy

Capture, annotation, clipboard and saving work locally. Project files (`.pinshot`) keep the original crop, including pixels under masks. Share a flattened PNG when hiding sensitive content.

**Ctrl + D** asks for confirmation before uploading a PNG to Litterbox with a requested one-hour retention time. Anyone with the link can access it. Photopea and Google Images actions ask before copying the image and opening your browser.

[Build and test](BUILDING.md) · [Report an issue](https://github.com/Vorand3Dart/Pinshot/issues) · [MIT license](LICENSE) · [Third-party notices](THIRD-PARTY-NOTICES.txt)
