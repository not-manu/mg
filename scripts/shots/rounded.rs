
#[cfg(test)]
mod rounded_tests {
    use ratatui_core::buffer::Buffer;
    use ratatui_core::layout::Rect;
    use ratatui_core::style::{Color, Style};
    use ratatui_core::widgets::Widget;

    use super::*;
    use crate::block::Block;
    use crate::borders::BorderType;

    fn render(gauge: Gauge, width: u16, height: u16) -> Buffer {
        let area = Rect::new(0, 0, width, height);
        let mut buffer = Buffer::empty(area);
        gauge.render(area, &mut buffer);
        buffer
    }

    #[test]
    fn rounded_block_keeps_ratio() {
        let block = Block::bordered().border_type(BorderType::Rounded);
        let gauge = Gauge::default().block(block).ratio(0.5);
        let buffer = render(gauge, 12, 3);
        assert_eq!(buffer[(0, 0)].symbol(), "╭");
        assert_eq!(buffer[(11, 2)].symbol(), "╯");
    }

    #[test]
    fn rounded_block_with_label() {
        let block = Block::bordered().border_type(BorderType::Rounded);
        let gauge = Gauge::default().block(block).percent(42).label("42%");
        let buffer = render(gauge, 16, 3);
        let row: String = (1..15).map(|x| buffer[(x, 1)].symbol().to_string()).collect();
        assert!(row.contains("42%"));
    }

    #[test]
    fn rounded_style_is_inherited() {
        let style = Style::new().fg(Color::Cyan);
        let block = Block::bordered().border_type(BorderType::Rounded).border_style(style);
        let gauge = Gauge::default().block(block).percent(100);
        let buffer = render(gauge, 10, 3);
        assert_eq!(buffer[(0, 0)].fg, Color::Cyan);
        assert_eq!(buffer[(9, 0)].fg, Color::Cyan);
    }

    #[test]
    fn zero_width_does_not_panic() {
        let block = Block::bordered().border_type(BorderType::Rounded);
        let gauge = Gauge::default().block(block).percent(50);
        render(gauge, 0, 3);
        render(gauge_default(), 2, 2);
    }

    fn gauge_default() -> Gauge<'static> {
        Gauge::default().percent(10)
    }
}
