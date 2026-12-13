# Nyan Progress Studio

An [OpenIDEA](https://openidea.sh) plugin by **IYsaa** that skins the status-bar background task progress indicator (`[[contributes.progressBar]]`, Plugin API 1.23) with classic Nyan Cat, 4 additional built-in animated skins, and a built-in **Skin Studio** where you can upload your own PNG, animated GIF, WebP, or SVG sprites!

为 [OpenIDEA](https://openidea.sh) 状态栏后台任务进度条打造的动画换肤插件（基于插件 API 1.23 `[[contributes.progressBar]]`），内置 5 套动态皮肤，并支持通过内置「皮肤工坊」上传自定义 PNG / GIF 动图 / WebP / SVG 皮肤与自动配色/残影尾迹！

## Features / 功能特性

- **5 Built-in Animated Skins / 5 套内置动画皮肤**:
  - **Nyan Cat（经典彩虹猫）**: Classic pixel Pop-Tart cat with wavy rainbow trail & twinkling stars
  - **Shiba Run（像素柴犬）**: Sprinting pixel Shiba Inu with warm sunset trail
  - **Pixel Rocket（像素火箭）**: Retro spacecraft with flickering plasma exhaust & starfield
  - **Mint Slime（薄荷史莱姆）**: Bouncy pixel slime with pastel bubble trail
  - **Cyber Pulse（赛博流光）**: Sleek neon cyan-to-magenta energy wave
- **Custom Skin Upload Studio / 自定义皮肤工坊**:
  - Open **Tools › Nyan Progress Studio: Open Skin Studio** (or `⌘⇧A` → `Skin Studio`) to upload your own **PNG / animated GIF / WebP / SVG** (≤ 1.5 MB).
  - **Animated GIFs play natively** via a dedicated sprite layer over the 60fps canvas trail.
  - **Auto-extracted color trail (`auto`)**: Automatically samples vibrant dominant colors from your uploaded image to generate a matching gradient + sparkle trail.
  - **Afterimage trail (`afterimage`)**: Renders fading motion afterimages of your uploaded sprite behind it, plus Rainbow Wave, Gradient, Cyber Neon, Sparkles, Solid, and None options.
  - Save up to 20 custom skins and switch anytime.
- **Built-in Demo Task / 一键演示**: Run **Tools › Nyan Progress Studio: Run Demo Progress** to preview both indeterminate bounce and 0%→100% progress right in the status bar.

## Capabilities / 所需权限说明

Only two low-risk capabilities are requested (no `process:`, `net:`, or `fs.` capabilities):

- `storage`: Persists your active skin selection and user-uploaded custom skins (base64 image data URLs + trail config) across IDE restarts.
- `events`: Subscribes to `settings-changed` so changes in Settings apply immediately to the status-bar progress indicator.

## Build from Source / 从源码构建

Requires Rust with the `wasm32-wasip2` target and `openidea-plugin` (API 1.23+ / OpenIDEA `0.1.60+`):

```sh
cargo test
openidea-plugin build
openidea-plugin link
```

## License

[MIT](LICENSE) © 2026 IYsaa
