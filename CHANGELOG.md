### 0.1.1

- 修复：选中皮肤在 IDE 重启后被重置回默认皮肤
- 修复：状态栏演示一开始显示默认皮肤，结束才切换成已选皮肤
- 修复：IDE 启动后插件未自动激活，需先执行一次命令才生效

---

- Fixed: the selected skin reset to the default after an IDE restart
- Fixed: the status-bar demo started with the default skin and only switched at the end
- Fixed: the plugin was not active right after IDE startup until a command ran

### 0.1.0

- 基于 OpenIDEA 插件 API 1.23 `[[contributes.progressBar]]` 实现状态栏进度条换肤
- 内置 5 套动态皮肤：Nyan Cat、像素柴犬、像素火箭、薄荷史莱姆、赛博流光
- 新增「皮肤工坊」弹窗，支持上传自定义 PNG / GIF 动图 / WebP / SVG 皮肤与自定义尾迹配色

---

- Status-bar progress bar skins built on OpenIDEA Plugin API 1.23 (`[[contributes.progressBar]]`)
- 5 built-in animated skins: Nyan Cat, Shiba Run, Pixel Rocket, Mint Slime, Cyber Pulse
- Built-in Skin Studio dialog supporting custom PNG / animated GIF / WebP / SVG uploads and trail customization
