//! THROWAWAY Phase 0 spike: same bar in Slint (coloured tiles stand in for icons).
slint::slint! {
    export component Bar inherits Window {
        no-frame: true; always-on-top: true; background: transparent;
        width: 324px; height: 60px; title: "Slint spike bar";
        Rectangle {
            border-radius: 20px; background: #161a22b0; border-width: 1px; border-color: #ffffff38;
            for i in 6: Rectangle {
                x: 6px + i * 52px; y: 6px; width: 52px; height: 48px; border-radius: 14px;
                background: t.has-hover ? #ffffff2e : transparent;
                animate background { duration: 140ms; easing: ease-out; }
                Rectangle { width: 32px; height: 32px; border-radius: 8px; background: hsv(i * 60, 0.6, 0.9); }
                t := TouchArea {}
            }
        }
    }
}
fn main() -> Result<(), slint::PlatformError> { Bar::new()?.run() }
