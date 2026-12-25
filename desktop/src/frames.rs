//! UNHUSH_FRAMES=1: pencerenin cizim olcumlerini saniyede bir stderr'e yazar. Yeniden cizim istemez, yalniz cizilenleri sayar.
use crate::app::Page;
use eframe::{
    egui::{Context, FullOutput},
    epaint::Primitive,
    glow::{self, HasContext},
};
use std::time::{Duration, Instant};

pub struct Frames {
    since: Instant,
    count: u32,
    /// Saniye; son satirdan beri cizilen karelerin islemci suresi
    cpu: Vec<f32>,
    /// Kose sayimi kareyi bir kez daha isler: o karenin suresi ortalamaya girmesin
    skip: bool,
    renderer: Option<String>,
}

impl Frames {
    pub fn wanted() -> Option<Self> {
        std::env::var("UNHUSH_FRAMES").is_ok_and(|v| v == "1").then(Self::new)
    }

    fn new() -> Self {
        Self { since: Instant::now(), count: 0, cpu: vec![], skip: false, renderer: None }
    }

    /// `cpu_usage` bir onceki karenindir; ekrani beklemek (vsync) icinde degildir.
    pub fn begin(&mut self, frame: &eframe::Frame) {
        self.renderer.get_or_insert_with(|| {
            // Baglam bu is parcaciginda ve cizim sirasinda etkindir
            frame.gl().map_or_else(|| "OpenGL yok".into(), |gl| unsafe { gl.get_parameter_string(glow::RENDERER) })
        });
        self.took(frame.info().cpu_usage);
    }

    fn took(&mut self, cpu: Option<f32>) {
        if !std::mem::take(&mut self.skip) {
            self.cpu.extend(cpu);
        }
    }

    /// Kare bitti; en az bir saniye gectiyse yazilacak satir
    pub fn end(&mut self, ctx: &Context, output: &FullOutput, page: Page) -> Option<String> {
        self.count += 1;
        let elapsed = self.since.elapsed();
        if elapsed < Duration::from_secs(1) {
            return None;
        }
        let scale = output.pixels_per_point;
        let vertices: usize = ctx
            .tessellate(output.shapes.clone(), scale)
            .iter()
            .map(|p| match &p.primitive {
                Primitive::Mesh(m) => m.vertices.len(),
                _ => 0,
            })
            .sum();
        let size = ctx.viewport_rect().size();
        let line = format!(
            "frames: {} in {:.2} s | cpu avg {:.2} ms, worst {:.2} ms | vertices {vertices} | GL_RENDERER {} | window {:.0}x{:.0} pt, {scale:.2} px/pt | page {page:?}",
            self.count,
            elapsed.as_secs_f32(),
            1000.0 * self.cpu.iter().sum::<f32>() / self.cpu.len().max(1) as f32,
            1000.0 * self.cpu.iter().copied().fold(0.0, f32::max),
            self.renderer.as_deref().unwrap_or("?"),
            size.x,
            size.y,
        );
        *self = Self { skip: true, renderer: self.renderer.take(), ..Self::new() };
        Some(line)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn one_line_a_second_without_its_own_cost() {
        let ctx = Context::default();
        let mut f = Frames::new();
        let draw = |f: &mut Frames, cpu: f32| {
            f.took(Some(cpu));
            let mut output = ctx.run_ui(Default::default(), |ui| {
                ui.label("x");
            });
            let line = f.end(&ctx, &output, Page::Home);
            output.textures_delta.clear(); // egui uygulanmamis dokulari hata sayar
            line
        };
        assert_eq!(draw(&mut f, 0.002), None);
        f.since -= Duration::from_secs(1);
        let line = draw(&mut f, 0.004).unwrap();
        assert!(line.starts_with("frames: 2 in 1.") && line.contains("avg 3.00 ms, worst 4.00 ms") && line.ends_with("page Home"), "{line}");
        assert!(!line.contains("vertices 0 "), "{line}");
        // Sayimin yapildigi kare atlanir
        assert_eq!(draw(&mut f, 9.0), None);
        assert!(f.cpu.is_empty() && f.count == 1);
    }
}
