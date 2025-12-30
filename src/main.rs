use accesskit::{
    Action, ActionHandler, ActionRequest, ActivationHandler, DeactivationHandler, Live, Node,
    NodeId, Role, Tree, TreeUpdate,
};
use accesskit_winit::Adapter;
use softbuffer::Surface;
use std::collections::HashMap;
use std::num::NonZeroU32;
use std::sync::Arc;
use winit::application::ApplicationHandler;
use winit::dpi::LogicalSize;
use winit::event::{ElementState, MouseButton, WindowEvent};
use winit::event_loop::{ActiveEventLoop, EventLoop};
use winit::keyboard::{Key, ModifiersState, NamedKey};
use winit::window::{Window, WindowAttributes, WindowId};

// Node IDs
const WINDOW_ID: NodeId = NodeId(0);
const BUTTON1_ID: NodeId = NodeId(1);
const BUTTON2_ID: NodeId = NodeId(2);
const LIVE_REGION_ID: NodeId = NodeId(3);

// Button dimensions
const BUTTON_WIDTH: u32 = 120;
const BUTTON_HEIGHT: u32 = 40;
const BUTTON_MARGIN: u32 = 20;
const BUTTON1_X: u32 = 50;
const BUTTON1_Y: u32 = 50;
const BUTTON2_X: u32 = 200;
const BUTTON2_Y: u32 = 50;

// Colors
const BG_COLOR: u32 = 0xFF_E0E0E0; // Light gray background
const BUTTON_COLOR: u32 = 0xFF_4080C0; // Blue button
const BUTTON_FOCUSED_COLOR: u32 = 0xFF_60A0E0; // Lighter blue when focused
const BUTTON_TEXT_COLOR: u32 = 0xFF_FFFFFF; // White text
const FOCUS_RING_COLOR: u32 = 0xFF_000000; // Black focus ring

#[derive(Clone, Copy, PartialEq, Eq)]
enum FocusedButton {
    Button1,
    Button2,
}

impl FocusedButton {
    fn node_id(&self) -> NodeId {
        match self {
            FocusedButton::Button1 => BUTTON1_ID,
            FocusedButton::Button2 => BUTTON2_ID,
        }
    }

    fn next(&self) -> Self {
        match self {
            FocusedButton::Button1 => FocusedButton::Button2,
            FocusedButton::Button2 => FocusedButton::Button1,
        }
    }

    fn prev(&self) -> Self {
        self.next() // With only 2 buttons, prev == next
    }
}

#[derive(Clone)]
struct ButtonRect {
    x: u32,
    y: u32,
    width: u32,
    height: u32,
}

impl ButtonRect {
    fn contains(&self, x: f64, y: f64) -> bool {
        let px = x as u32;
        let py = y as u32;
        px >= self.x && px < self.x + self.width && py >= self.y && py < self.y + self.height
    }
}

struct AppState {
    window: Arc<Window>,
    surface: Surface<Arc<Window>, Arc<Window>>,
    adapter: Adapter,
    focused: FocusedButton,
    live_region_text: String,
    modifiers: ModifiersState,
    cursor_position: Option<(f64, f64)>,
    button1_rect: ButtonRect,
    button2_rect: ButtonRect,
}

impl AppState {
    fn new(window: Arc<Window>, adapter: Adapter) -> Self {
        let context = softbuffer::Context::new(window.clone()).expect("Failed to create context");
        let surface =
            Surface::new(&context, window.clone()).expect("Failed to create surface");

        Self {
            window,
            surface,
            adapter,
            focused: FocusedButton::Button1,
            live_region_text: String::new(),
            modifiers: ModifiersState::empty(),
            cursor_position: None,
            button1_rect: ButtonRect {
                x: BUTTON1_X,
                y: BUTTON1_Y,
                width: BUTTON_WIDTH,
                height: BUTTON_HEIGHT,
            },
            button2_rect: ButtonRect {
                x: BUTTON2_X,
                y: BUTTON2_Y,
                width: BUTTON_WIDTH,
                height: BUTTON_HEIGHT,
            },
        }
    }

    fn build_button_node(&self, id: NodeId, label: &str) -> Node {
        let mut node = Node::new(Role::Button);
        node.set_label(label);
        node.add_action(Action::Click);
        node.add_action(Action::Focus);

        // Set bounds
        let (x, y) = if id == BUTTON1_ID {
            (BUTTON1_X, BUTTON1_Y)
        } else {
            (BUTTON2_X, BUTTON2_Y)
        };

        node.set_bounds(accesskit::Rect {
            x0: x as f64,
            y0: y as f64,
            x1: (x + BUTTON_WIDTH) as f64,
            y1: (y + BUTTON_HEIGHT) as f64,
        });

        node
    }

    fn build_live_region_node(&self) -> Node {
        let mut node = Node::new(Role::Label);
        node.set_value(self.live_region_text.clone());
        node.set_live(Live::Polite);
        node.set_bounds(accesskit::Rect {
            x0: BUTTON1_X as f64,
            y0: (BUTTON1_Y + BUTTON_HEIGHT + BUTTON_MARGIN) as f64,
            x1: (BUTTON2_X + BUTTON_WIDTH) as f64,
            y1: (BUTTON1_Y + BUTTON_HEIGHT + BUTTON_MARGIN + 30) as f64,
        });
        node
    }

    fn build_window_node(&self) -> Node {
        let mut node = Node::new(Role::Window);
        node.set_label("Accessible Buttons Demo");
        node.set_children(vec![BUTTON1_ID, BUTTON2_ID, LIVE_REGION_ID]);
        node
    }

    fn build_initial_tree(&self) -> TreeUpdate {
        let nodes = vec![
            (WINDOW_ID, self.build_window_node()),
            (BUTTON1_ID, self.build_button_node(BUTTON1_ID, "Button 1")),
            (BUTTON2_ID, self.build_button_node(BUTTON2_ID, "Button 2")),
            (LIVE_REGION_ID, self.build_live_region_node()),
        ];

        TreeUpdate {
            nodes,
            tree: Some(Tree::new(WINDOW_ID)),
            focus: BUTTON1_ID,
        }
    }

    fn update_focus(&mut self, new_focus: FocusedButton) {
        if self.focused != new_focus {
            self.focused = new_focus;

            // Send focus update to accessibility tree (just update the focus field)
            let update = TreeUpdate {
                nodes: vec![],
                tree: None,
                focus: new_focus.node_id(),
            };
            self.adapter.update_if_active(|| update);

            self.window.request_redraw();
        }
    }

    fn activate_button(&mut self, button: FocusedButton) {
        let button_name = match button {
            FocusedButton::Button1 => "Button 1",
            FocusedButton::Button2 => "Button 2",
        };

        self.live_region_text = format!("{} was pressed", button_name);
        println!("{}", self.live_region_text);

        // Update the live region in the accessibility tree
        let update = TreeUpdate {
            nodes: vec![(LIVE_REGION_ID, self.build_live_region_node())],
            tree: None,
            focus: self.focused.node_id(),
        };
        self.adapter.update_if_active(|| update);

        self.window.request_redraw();
    }

    fn handle_action(&mut self, request: ActionRequest) {
        match request.action {
            Action::Focus => {
                if request.target == BUTTON1_ID {
                    self.update_focus(FocusedButton::Button1);
                } else if request.target == BUTTON2_ID {
                    self.update_focus(FocusedButton::Button2);
                }
            }
            Action::Click => {
                if request.target == BUTTON1_ID {
                    self.update_focus(FocusedButton::Button1);
                    self.activate_button(FocusedButton::Button1);
                } else if request.target == BUTTON2_ID {
                    self.update_focus(FocusedButton::Button2);
                    self.activate_button(FocusedButton::Button2);
                }
            }
            _ => {}
        }
    }

    fn draw(&mut self) {
        let size = self.window.inner_size();
        if size.width == 0 || size.height == 0 {
            return;
        }

        self.surface
            .resize(
                NonZeroU32::new(size.width).unwrap(),
                NonZeroU32::new(size.height).unwrap(),
            )
            .expect("Failed to resize surface");

        let mut buffer = self.surface.buffer_mut().expect("Failed to get buffer");

        // Fill background
        buffer.fill(BG_COLOR);

        // Copy values needed for drawing
        let button1_rect = self.button1_rect.clone();
        let button2_rect = self.button2_rect.clone();
        let focused = self.focused;
        let live_region_text = self.live_region_text.clone();

        // Draw buttons
        draw_button(
            &mut buffer,
            size.width,
            &button1_rect,
            "Button 1",
            focused == FocusedButton::Button1,
        );
        draw_button(
            &mut buffer,
            size.width,
            &button2_rect,
            "Button 2",
            focused == FocusedButton::Button2,
        );

        // Draw live region text
        draw_text(
            &mut buffer,
            size.width,
            BUTTON1_X as i32,
            (BUTTON1_Y + BUTTON_HEIGHT + BUTTON_MARGIN + 10) as i32,
            &live_region_text,
            0xFF_000000,
        );

        buffer.present().expect("Failed to present buffer");
    }

    fn button_at_position(&self, x: f64, y: f64) -> Option<FocusedButton> {
        if self.button1_rect.contains(x, y) {
            Some(FocusedButton::Button1)
        } else if self.button2_rect.contains(x, y) {
            Some(FocusedButton::Button2)
        } else {
            None
        }
    }
}

fn draw_button(buffer: &mut [u32], stride: u32, rect: &ButtonRect, label: &str, focused: bool) {
    let color = if focused {
        BUTTON_FOCUSED_COLOR
    } else {
        BUTTON_COLOR
    };

    // Draw focus ring if focused
    if focused {
        let ring_size = 3u32;
        for y in (rect.y.saturating_sub(ring_size))..(rect.y + rect.height + ring_size) {
            for x in (rect.x.saturating_sub(ring_size))..(rect.x + rect.width + ring_size) {
                let in_outer = x >= rect.x.saturating_sub(ring_size)
                    && x < rect.x + rect.width + ring_size
                    && y >= rect.y.saturating_sub(ring_size)
                    && y < rect.y + rect.height + ring_size;
                let in_inner =
                    x >= rect.x && x < rect.x + rect.width && y >= rect.y && y < rect.y + rect.height;

                if in_outer && !in_inner {
                    let idx = (y * stride + x) as usize;
                    if idx < buffer.len() {
                        buffer[idx] = FOCUS_RING_COLOR;
                    }
                }
            }
        }
    }

    // Draw button background
    for y in rect.y..(rect.y + rect.height) {
        for x in rect.x..(rect.x + rect.width) {
            let idx = (y * stride + x) as usize;
            if idx < buffer.len() {
                buffer[idx] = color;
            }
        }
    }

    // Draw simple centered text
    let text_x = rect.x as i32 + (rect.width as i32 / 2) - (label.len() as i32 * 3);
    let text_y = rect.y as i32 + (rect.height as i32 / 2) - 3;
    draw_text(buffer, stride, text_x, text_y, label, BUTTON_TEXT_COLOR);
}

fn draw_text(buffer: &mut [u32], stride: u32, x: i32, y: i32, text: &str, color: u32) {
    // Simplified 5x7 bitmap font for basic characters
    let font: HashMap<char, [u8; 7]> = [
        ('B', [0b11110, 0b10001, 0b11110, 0b10001, 0b10001, 0b11110, 0b00000]),
        ('u', [0b00000, 0b00000, 0b10001, 0b10001, 0b10001, 0b01111, 0b00000]),
        ('t', [0b00100, 0b00100, 0b01110, 0b00100, 0b00100, 0b00011, 0b00000]),
        ('o', [0b00000, 0b00000, 0b01110, 0b10001, 0b10001, 0b01110, 0b00000]),
        ('n', [0b00000, 0b00000, 0b11110, 0b10001, 0b10001, 0b10001, 0b00000]),
        (' ', [0b00000, 0b00000, 0b00000, 0b00000, 0b00000, 0b00000, 0b00000]),
        ('1', [0b00100, 0b01100, 0b00100, 0b00100, 0b00100, 0b01110, 0b00000]),
        ('2', [0b01110, 0b10001, 0b00010, 0b00100, 0b01000, 0b11111, 0b00000]),
        ('w', [0b00000, 0b00000, 0b10001, 0b10101, 0b10101, 0b01010, 0b00000]),
        ('a', [0b00000, 0b00000, 0b01110, 0b00001, 0b01111, 0b01111, 0b00000]),
        ('s', [0b00000, 0b00000, 0b01111, 0b10000, 0b01110, 0b11110, 0b00000]),
        ('p', [0b00000, 0b00000, 0b11110, 0b10001, 0b11110, 0b10000, 0b10000]),
        ('r', [0b00000, 0b00000, 0b10110, 0b11001, 0b10000, 0b10000, 0b00000]),
        ('e', [0b00000, 0b00000, 0b01110, 0b11111, 0b10000, 0b01110, 0b00000]),
        ('d', [0b00001, 0b00001, 0b01111, 0b10001, 0b10001, 0b01111, 0b00000]),
    ]
    .into_iter()
    .collect();

    let mut cursor_x = x;
    for ch in text.chars() {
        if let Some(glyph) = font.get(&ch) {
            for (row_idx, row) in glyph.iter().enumerate() {
                for col in 0..5 {
                    if (row >> (4 - col)) & 1 == 1 {
                        let px = cursor_x + col;
                        let py = y + row_idx as i32;
                        if px >= 0 && py >= 0 {
                            let idx = (py as u32 * stride + px as u32) as usize;
                            if idx < buffer.len() {
                                buffer[idx] = color;
                            }
                        }
                    }
                }
            }
        }
        cursor_x += 6;
    }
}

struct ActionHandlerImpl {
    event_loop_proxy: winit::event_loop::EventLoopProxy<AccessKitEvent>,
}

impl ActionHandler for ActionHandlerImpl {
    fn do_action(&mut self, request: ActionRequest) {
        let _ = self.event_loop_proxy.send_event(AccessKitEvent::Action(request));
    }
}

struct ActivationHandlerImpl;

impl ActivationHandler for ActivationHandlerImpl {
    fn request_initial_tree(&mut self) -> Option<TreeUpdate> {
        // We'll provide the initial tree through the adapter later
        None
    }
}

struct DeactivationHandlerImpl;

impl DeactivationHandler for DeactivationHandlerImpl {
    fn deactivate_accessibility(&mut self) {
        // Nothing special needed on deactivation
    }
}

#[derive(Debug)]
enum AccessKitEvent {
    Action(ActionRequest),
}

struct App {
    state: Option<AppState>,
    event_loop_proxy: winit::event_loop::EventLoopProxy<AccessKitEvent>,
}

impl App {
    fn new(event_loop_proxy: winit::event_loop::EventLoopProxy<AccessKitEvent>) -> Self {
        Self {
            state: None,
            event_loop_proxy,
        }
    }
}

impl ApplicationHandler<AccessKitEvent> for App {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        if self.state.is_some() {
            return;
        }

        let window_attrs = WindowAttributes::default()
            .with_title("Accessible Buttons Demo")
            .with_inner_size(LogicalSize::new(400, 200));

        let window = Arc::new(
            event_loop
                .create_window(window_attrs)
                .expect("Failed to create window"),
        );

        let action_handler = ActionHandlerImpl {
            event_loop_proxy: self.event_loop_proxy.clone(),
        };

        let adapter = Adapter::with_direct_handlers(
            &window,
            ActivationHandlerImpl,
            action_handler,
            DeactivationHandlerImpl,
        );

        let mut state = AppState::new(window.clone(), adapter);

        // Provide the initial tree
        let initial_tree = state.build_initial_tree();
        state.adapter.update_if_active(|| initial_tree);

        self.state = Some(state);
    }

    fn window_event(&mut self, event_loop: &ActiveEventLoop, _id: WindowId, event: WindowEvent) {
        let Some(state) = self.state.as_mut() else {
            return;
        };

        // Let AccessKit process the event first
        state.adapter.process_event(&state.window, &event);

        match event {
            WindowEvent::CloseRequested => {
                event_loop.exit();
            }
            WindowEvent::RedrawRequested => {
                state.draw();
            }
            WindowEvent::Resized(_) => {
                state.window.request_redraw();
            }
            WindowEvent::ModifiersChanged(modifiers) => {
                state.modifiers = modifiers.state();
            }
            WindowEvent::KeyboardInput { event, .. } => {
                if event.state == ElementState::Pressed {
                    match event.logical_key {
                        Key::Named(NamedKey::Tab) => {
                            let new_focus = if state.modifiers.shift_key() {
                                state.focused.prev()
                            } else {
                                state.focused.next()
                            };
                            state.update_focus(new_focus);
                        }
                        Key::Named(NamedKey::Enter) | Key::Named(NamedKey::Space) => {
                            state.activate_button(state.focused);
                        }
                        _ => {}
                    }
                }
            }
            WindowEvent::CursorMoved { position, .. } => {
                state.cursor_position = Some((position.x, position.y));
            }
            WindowEvent::MouseInput {
                state: ElementState::Pressed,
                button: MouseButton::Left,
                ..
            } => {
                if let Some((x, y)) = state.cursor_position {
                    if let Some(button) = state.button_at_position(x, y) {
                        state.update_focus(button);
                        state.activate_button(button);
                    }
                }
            }
            _ => {}
        }
    }

    fn user_event(&mut self, _event_loop: &ActiveEventLoop, event: AccessKitEvent) {
        let Some(state) = self.state.as_mut() else {
            return;
        };

        match event {
            AccessKitEvent::Action(request) => {
                state.handle_action(request);
            }
        }
    }
}

fn main() {
    let event_loop = EventLoop::with_user_event()
        .build()
        .expect("Failed to create event loop");

    let proxy = event_loop.create_proxy();
    let mut app = App::new(proxy);

    event_loop.run_app(&mut app).expect("Event loop failed");
}
