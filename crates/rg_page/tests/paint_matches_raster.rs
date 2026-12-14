//! The page painted in a window matches the software rasterizer's picture of it, for every
//! built-in theme. It needs GPUI's real offscreen renderer (Metal on macOS, WGPU on Linux).

fn main() {
    #[cfg(any(target_os = "macos", target_os = "linux"))]
    comparison::run();
    #[cfg(not(any(target_os = "macos", target_os = "linux")))]
    println!("paint_matches_raster: skipped, no offscreen renderer on this platform");
}

#[cfg(any(target_os = "macos", target_os = "linux"))]
mod comparison {
    use std::sync::Arc;

    use gpui_kit::{
        AppContext as _, Bounds, Context, HeadlessAppContext, IntoElement, ParentElement as _,
        Render, Styled as _, Task, Window, WindowBounds, WindowOptions, assets::Assets, canvas,
        div, point, px, size, test::TestWindowExt as _,
    };
    use image::RgbaImage;
    use rg_layout::{LayoutOptions, Layouter};
    use rg_model::fixtures::alex_morgan;
    use rg_model::{LangTag, PageSize, resolve};
    use rg_page::{paint_page, register_fonts};
    use rg_scene::Page;

    /// Pixels per point the page is painted at, before the window's scale factor.
    const ZOOM: f32 = 1.0;
    /// A channel difference above this counts as a visibly different pixel.
    const VISIBLE: u8 = 64;
    /// The most the average channel may differ (0 to 255).
    const MAX_MEAN: f64 = 2.0;
    /// The largest share of visibly different pixels.
    const MAX_VISIBLE_SHARE: f64 = 0.01;

    struct Sheet(Arc<Page>);

    impl Render for Sheet {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            let page = self.0.clone();
            div().size_full().child(
                canvas(
                    |_, _, _| {},
                    move |bounds, (), window, cx| {
                        paint_page(
                            &page,
                            &rg_scene::Images::new(),
                            bounds.origin,
                            ZOOM,
                            window,
                            cx,
                        );
                    },
                )
                .size_full(),
            )
        }
    }

    fn ready<T: 'static>(task: Task<T>) -> T {
        use std::future::Future as _;
        let mut task = std::pin::pin!(task);
        match task
            .as_mut()
            .poll(&mut std::task::Context::from_waker(std::task::Waker::noop()))
        {
            std::task::Poll::Ready(output) => output,
            std::task::Poll::Pending => panic!("the window has not opened"),
        }
    }

    fn first_page(theme: &rg_theme::Theme) -> Arc<Page> {
        let resume = alex_morgan();
        let lang = LangTag::parse("en").unwrap();
        let resolved = resolve(&resume, &resume.versions[0].id, &lang);
        let layout =
            Layouter::new().layout(&resolved, theme, PageSize::A4, &LayoutOptions::default());
        Arc::new(layout.document.pages[0].clone())
    }

    /// Texts in scripts the bundled fonts lack, by language: a name and a headline.
    const SCRIPTS: &[(&str, &str, &str)] = &[
        ("ja", "山田 太郎", "ソフトウェアエンジニア・決済サービス"),
        ("zh", "王小明", "软件工程师"),
        ("ko", "김민준", "소프트웨어 엔지니어"),
        ("hi", "राहुल शर्मा", "सॉफ्टवेयर इंजीनियर"),
    ];

    /// The first page of the sample in `lang` with the name and headline replaced; `None` when
    /// no installed font prints them.
    fn page_in_script(lang: &str, name: &str, headline: &str) -> Option<Arc<Page>> {
        let resume = alex_morgan();
        let tag = LangTag::parse(lang).unwrap();
        let mut resolved = resolve(&resume, &resume.versions[0].id, &tag);
        name.clone_into(&mut resolved.header.name.text);
        headline.clone_into(&mut resolved.header.headline.text);
        let theme = rg_theme::builtin_by_id("standard").unwrap();
        let layout = Layouter::new().layout(
            &resolved,
            theme,
            PageSize::A4,
            &LayoutOptions::for_resume(&resolved),
        );
        layout
            .report
            .unprintable_characters
            .is_empty()
            .then(|| Arc::new(layout.document.pages[0].clone()))
    }

    fn painted(cx: &mut HeadlessAppContext, page: &Arc<Page>) -> RgbaImage {
        let bounds = Bounds {
            origin: point(px(0.), px(0.)),
            size: size(
                px((page.size.width * ZOOM).ceil()),
                px((page.size.height * ZOOM).ceil()),
            ),
        };
        let sheet = page.clone();
        let opening = cx.update(|cx| {
            gpui_kit::open_window(
                WindowOptions {
                    window_bounds: Some(WindowBounds::Windowed(bounds)),
                    focus: false,
                    show: false,
                    ..WindowOptions::default()
                },
                cx,
                move |_, cx| cx.new(|_| Sheet(sheet)),
            )
        });
        cx.run_until_parked();
        let (handle, _) = ready(opening).unwrap();
        cx.update_window(handle, |_, window, cx| window.render_frame(cx))
            .unwrap();
        cx.capture_screenshot(handle)
            .expect("offscreen rendering is available")
    }

    struct Difference {
        mean: f64,
        visible_share: f64,
        max: u8,
    }

    fn difference(painted: &RgbaImage, rasterized: &tiny_skia::Pixmap) -> Difference {
        let width = painted.width().min(rasterized.width());
        let height = painted.height().min(rasterized.height());
        let (mut total, mut visible, mut max) = (0u64, 0u64, 0u8);
        for y in 0..height {
            for x in 0..width {
                let a = painted.get_pixel(x, y).0;
                let b = rasterized.pixel(x, y).unwrap().demultiply();
                let channels = [b.red(), b.green(), b.blue()];
                let worst = (0..3).map(|i| a[i].abs_diff(channels[i])).max().unwrap();
                total += (0..3)
                    .map(|i| u64::from(a[i].abs_diff(channels[i])))
                    .sum::<u64>();
                visible += u64::from(worst > VISIBLE);
                max = max.max(worst);
            }
        }
        let pixels = f64::from(width) * f64::from(height);
        #[allow(clippy::cast_precision_loss)] // pixel counts of one page fit in an f64
        Difference {
            mean: total as f64 / (pixels * 3.0),
            visible_share: visible as f64 / pixels,
            max,
        }
    }

    pub fn run() {
        let mut cx = HeadlessAppContext::with_platform(
            gpui_kit::platform::current_platform(true).text_system(),
            Arc::new(Assets),
            gpui_kit::platform::current_headless_renderer,
        );
        cx.update(gpui_kit::init);
        cx.update(register_fonts).expect("the resume fonts load");
        let save = std::env::var_os("RG_PAGE_SAVE").map(std::path::PathBuf::from);
        let mut failures = Vec::new();
        let mut pages: Vec<(String, Arc<Page>)> = rg_theme::builtin()
            .iter()
            .map(|theme| (theme.id.clone(), first_page(theme)))
            .collect();
        // Fonts found on the system are painted too, with the text system or as outlines.
        for (lang, name, headline) in SCRIPTS {
            match page_in_script(lang, name, headline) {
                Some(page) => pages.push((format!("standard-{lang}"), page)),
                None => println!("no installed font prints {lang}; skipped"),
            }
        }
        for (id, page) in pages {
            let image = painted(&mut cx, &page);
            #[allow(clippy::cast_precision_loss)] // image widths are small
            let scale = image.width() as f32 / page.size.width.ceil();
            let rasterized =
                rg_raster::render_page(&page, &rg_scene::Images::new(), ZOOM * scale).unwrap();
            let found = difference(&image, &rasterized);
            println!(
                "{:<12} {}x{} mean {:.3} visible {:.3}% max {}",
                id,
                image.width(),
                image.height(),
                found.mean,
                found.visible_share * 100.0,
                found.max
            );
            if let Some(folder) = &save {
                std::fs::create_dir_all(folder).unwrap();
                image.save(folder.join(format!("{id}-window.png"))).unwrap();
                rasterized
                    .save_png(folder.join(format!("{id}-raster.png")))
                    .unwrap();
            }
            if found.mean > MAX_MEAN || found.visible_share > MAX_VISIBLE_SHARE {
                failures.push(id);
            }
        }
        assert!(
            failures.is_empty(),
            "the window paints these themes differently from the rasterizer: {failures:?}"
        );
    }
}
