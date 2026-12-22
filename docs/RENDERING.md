# Current rendering pipeline

The app renders the same slide in up to three places:

1. **Operator preview** — `AudiencePreviewControl`: `SlideCanvas` (WinForms) for still backgrounds, or WPF `VideoPreviewSurface` for video backgrounds.
2. **WinForms projector** — `ProjectorForm` hosts a `SlideCanvas` docked full-screen.
3. **WPF video projector** — `VideoProjectorWindow` with `MediaElement`, background image, `TextBlock` lyrics, logo image and shade border.

Any visual change must be made in all renderers. `AGENTS.md` also lists the slide-list owner-draw code as a third place for list visuals.

## Data flow

```
lyrics / theme / control change
  -> RebuildSlides()        (lyrics or max lines or AutoFit)
     -> SlideDeck: slides + verse slide indexes
  -> RefreshSlides()        (slide selection, formatting, background, stage)
     -> AudiencePreview.UpdatePreview(text, theme)
     -> ProjectorForm.SetSlide(text, theme)        -> SlideCanvas
     -> VideoProjectorWindow.SetSlide(text, theme) -> WPF tree
     -> ProjectorForm.SetStage / VideoProjectorWindow.SetStage
```

`RebuildSlides` splits lyrics into verses/slides. `RefreshSlides` does not rebuild slides; it pushes the current slide text and theme to every live renderer.

## WinForms renderer (`SlideCanvas.OnPaint`)

Order of layers:

1. Fill whole control with surround colour `rgb(25,31,40)`.
2. Compute canvas rectangle: `FitAspect(ClientRectangle, theme.AspectRatio)`. Centred letterbox; `Current` uses full control.
3. **Stage Black**: fill canvas black and stop (no background, no logo, no brightness overlay).
4. Draw background:
   - fill with `theme.BackgroundColor`;
   - if an image exists, draw it into `Cover(canvas, image size)` (scaled up to cover, centred, cropped by canvas clip).
5. **Stage Logo**: draw logo with `UniformToFill`-style cover (`max(canvasW/logoW, canvasH/logoH)`), then brightness overlay, stop.
6. **Stage Slide** (and Background stage skips this block):
   - Save graphics state.
   - Zoom transitions: scale around canvas centre (`ZoomIn`: 0.92 -> 1.0, `ZoomOut`: 1.08 -> 1.0).
   - Scan/Discover: clip to reveal rectangle (`RevealRectangle`).
   - Diamond: clip to diamond polygon (`DiamondPath`).
   - Cross fade: draw previous slide text at opacity `1 - progress` first.
   - Opacity for Fade/CrossFade/Discover is progress; other transitions draw at 1.
   - Discover: offset the new text by 8% of canvas width in the opposite direction of the named side.
   - Draw text at the computed opacity.
   - Restore graphics state.
7. Draw brightness overlay over the canvas (`Brightness` 0-100; 50 none; below darkens with black, above whitens with white).

### Text layout (`DrawText`)

- Fill canvas with black shade at alpha 35 * opacity.
- Text area: left/right margin 8% of canvas width; top/bottom margin 12% of canvas height. Width = `max(40, canvasWidth - 16%)`.
- Base font size = `max(12, canvasWidth * theme.FontSize / 1280)` pixels.
- If `AutoFit` or `ForceAutoFit`: binary search the largest integer size between 12 and the chosen size where measured wrapped height fits the text area. Result cached (64 entries).
- Subscript/superscript multiply size by 0.72 and shift Y by +/-0.35 * size.
- Split on newlines; each line height = `max(font height, wrapped measure height) * max(0.8, LineSpacing)`.
- Block is vertically centred; each line is drawn with shadow offset (+3,+4) at alpha 190 when Shadow is on; optional highlight rectangle behind non-empty lines; alignment left/centre/right (Justify maps to centre).
- Font family uses `BundledFonts` private fonts if the name matches one of the four Telugu fonts, else the installed family name.

### Transition timer

`SlideCanvas` uses a 16 ms timer. Progress increases by `16 / max(1, TransitionDurationMs)` per tick until 1. Only animates when the new slide text differs and a transition other than None is set and there was previous text.

## WPF video renderer (`VideoProjectorWindow`)

Stack inside the canvas grid: background image, `MediaElement` (UniformToFill, muted), `TextBlock` lyrics, logo `Image`, shade `Border` (alpha 35, z-index 10). Order differs slightly from WinForms: lyrics are below shade, logo sits above lyrics but below shade.

- Canvas sizing duplicates `FitAspect` using WPF layout sizes.
- Text block always has margin 80 (fixed pixels, not proportional) and centres text vertically/horizontally.
- Base font size = `max(24, FontSize * max(1, ActualWidth / 1280))`; AutoFit uses WPF `FormattedText` binary search between 12 and base size with available size `canvas - 160`. Cache 256 entries.
- Line height = `fontSize * max(0.8, LineSpacing)` with block line stacking.
- Shadow is a `DropShadowEffect` (blur 5, depth 3, opacity 0.85).
- Highlight is the `TextBlock.Background` brush (a block background, not per-line).
- Underline/strikeout use `TextDecorations`; both can be combined.
- Brightness uses a `Border` overlay brush; same alpha formula.
- Transitions use `WpfTextTransition.Play` (storyboards, including a temporary outgoing TextBlock for cross fade).
- Caches fonts, brushes, decorations and style values by field comparison to avoid re-applying unchanged properties.
- Video only opens when file exists and the window is loaded; loop handled on `MediaEnded`; Esc/F5/arrows via window key handler.

## Preview differences

`AudiencePreviewControl` switches to the WPF `VideoPreviewSurface` when `BackgroundVideoPath` exists. That surface duplicates a subset of the WPF projector and adds media open/fail events plus play/pause/seek/restart. Otherwise it uses `SlideCanvas`, so preview matches the WinForms projector and not the WPF projector.

## Known parity and correctness risks

- Text area is proportional (8%/12%) in WinForms and fixed margin 80 in WPF, so AutoFit can choose different sizes.
- Highlight is per-line in WinForms and a block background in WPF.
- Brightness overlay is applied after text in both, but the WPF shade border is always below the logo in z-order while WinForms draws brightness after the logo.
- `FitFontSize` cache key omits `theme` properties other than family/style/area/start/text (line spacing, bold included via style but underline etc. not) — a latent stale-cache risk.
- `SlideCanvas.Theme` is shared by reference; mutation of the theme followed by `Invalidate` works because paint reads live values.
- Video rendering depends on WPF MediaElement codecs; failures raise `MediaFailed` and show "Video unavailable" in preview but are silent on projector.
