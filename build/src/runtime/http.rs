
use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::Mutex;
use std::thread;
use std::collections::HashMap;

type RouteHandler = extern "C" fn() -> *mut i8;

#[derive(Clone)]
struct Route {
    method: String,
    path: String,
    handler: RouteHandler,
}

struct Router {
    routes: Vec<Route>,
}

lazy_static::lazy_static! {
    static ref ROUTER: Mutex<Router> = Mutex::new(Router { routes: vec![] });
}

// ============================================================================
// React-like Virtual DOM Engine
// ============================================================================

#[derive(Clone, Debug)]
pub enum VNode {
    Element {
        tag: String,
        props: HashMap<String, String>,
        children: Vec<VNode>,
    },
    Text(String),
}

impl VNode {
    pub fn element(tag: &str) -> VNodeBuilder {
        VNodeBuilder {
            tag: tag.to_string(),
            props: HashMap::new(),
            children: vec![],
        }
    }

    pub fn text(s: &str) -> VNode {
        VNode::Text(s.to_string())
    }

    pub fn render(&self) -> String {
        match self {
            VNode::Text(s) => s.clone(),
            VNode::Element { tag, props, children } => {
                let props_str: String = props.iter()
                    .map(|(k, v)| {
                        let key = if k == "className" { "class" } else { k.as_str() };
                        format!(" {}=\"{}\"", key, v)
                    })
                    .collect();
                let children_str: String = children.iter().map(|c| c.render()).collect();
                
                // Self-closing tags
                if children.is_empty() && ["img", "br", "hr", "input"].contains(&tag.as_str()) {
                    format!("<{}{}/>", tag, props_str)
                } else {
                    format!("<{}{}>{}</{}>", tag, props_str, children_str, tag)
                }
            }
        }
    }
}

pub struct VNodeBuilder {
    tag: String,
    props: HashMap<String, String>,
    children: Vec<VNode>,
}

impl VNodeBuilder {
    pub fn prop(mut self, key: &str, value: &str) -> Self {
        self.props.insert(key.to_string(), value.to_string());
        self
    }

    pub fn child(mut self, node: VNode) -> Self {
        self.children.push(node);
        self
    }

    pub fn children(mut self, nodes: Vec<VNode>) -> Self {
        self.children.extend(nodes);
        self
    }

    pub fn build(self) -> VNode {
        VNode::Element {
            tag: self.tag,
            props: self.props,
            children: self.children,
        }
    }
}

// ============================================================================
// Component System (React-like)
// ============================================================================

pub struct UIComponent {
    pub name: String,
    pub props: HashMap<String, String>,
}

impl UIComponent {
    pub fn new(name: &str) -> Self {
        UIComponent { name: name.to_string(), props: HashMap::new() }
    }

    pub fn with_prop(mut self, key: &str, value: &str) -> Self {
        self.props.insert(key.to_string(), value.to_string());
        self
    }

    pub fn render(&self) -> String {
        // Built-in components
        match self.name.as_str() {
            "Card" => {
                let title = self.props.get("title").map(|s| s.as_str()).unwrap_or("Card");
                VNode::element("div")
                    .prop("className", "wc-card")
                    .child(VNode::element("h3").child(VNode::text(title)).build())
                    .child(VNode::element("div").prop("className", "card-body").build())
                    .build()
                    .render()
            },
            "Button" => {
                let label = self.props.get("label").map(|s| s.as_str()).unwrap_or("Click");
                let onclick = self.props.get("onClick").map(|s| s.as_str()).unwrap_or("");
                VNode::element("button")
                    .prop("className", "wc-button")
                    .prop("onclick", onclick)
                    .child(VNode::text(label))
                    .build()
                    .render()
            },
            "UserDashboard" => {
                let name = self.props.get("name").map(|s| s.as_str()).unwrap_or("Guest");
                VNode::element("div")
                    .prop("className", "wc-dashboard")
                    .prop("data-react-root", "true")
                    .child(VNode::element("header")
                        .child(VNode::element("h1").child(VNode::text(&format!("Welcome, {}", name))).build())
                        .build())
                    .child(VNode::element("main")
                        .child(VNode::element("p")
                            .child(VNode::text("Status: "))
                            .child(VNode::element("span").prop("style", "color: green").child(VNode::text("Active")).build())
                            .build())
                        .build())
                    .build()
                    .render()
            },
            _ => format!("<{} />", self.name)
        }
    }
}

// ============================================================================
// HTTP Server with JSON Support
// ============================================================================

pub fn json_response(data: &str) -> String {
    format!(
        "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\n\r\n{}",
        data.len(), data
    )
}

pub fn html_response(html: &str) -> String {
    format!(
        "HTTP/1.1 200 OK\r\nContent-Type: text/html; charset=utf-8\r\nContent-Length: {}\r\n\r\n{}",
        html.len(), html
    )
}

#[no_mangle]
pub extern "C" fn wc_server_add_route(method: *const i8, path: *const i8, handler: RouteHandler) {
    let method = unsafe { std::ffi::CStr::from_ptr(method).to_string_lossy().into_owned() };
    let path = unsafe { std::ffi::CStr::from_ptr(path).to_string_lossy().into_owned() };
    let mut router = ROUTER.lock().unwrap();
    router.routes.push(Route { method, path, handler });
}

#[no_mangle]
pub extern "C" fn wc_server_start(port: i32) {
    let addr = format!("0.0.0.0:{}", port);
    println!("🚀 WCLANG Server starting on http://{}", addr);
    let listener = TcpListener::bind(&addr).unwrap();

    for stream in listener.incoming() {
        match stream {
            Ok(stream) => {
                thread::spawn(|| handle_connection(stream));
            }
            Err(e) => eprintln!("Connection failed: {}", e),
        }
    }
}

fn handle_connection(mut stream: TcpStream) {
    let mut buffer = [0; 4096];
    if stream.read(&mut buffer).is_err() { return; }
    
    let request = String::from_utf8_lossy(&buffer);
    let first_line = request.lines().next().unwrap_or("");
    let parts: Vec<&str> = first_line.split_whitespace().collect();
    if parts.len() < 2 { return; }
    
    let method = parts[0];
    let path = parts[1];
    
    let response = {
        let router = ROUTER.lock().unwrap();
        match router.routes.iter().find(|r| r.method == method && r.path == path) {
            Some(route) => {
                let ptr = (route.handler)();
                let body = if ptr.is_null() {
                    "OK".to_string()
                } else {
                    unsafe { std::ffi::CStr::from_ptr(ptr).to_string_lossy().into_owned() }
                };
                html_response(&body)
            }
            None => {
                let not_found = r#"{"error": "Not Found"}"#;
                format!("HTTP/1.1 404 NOT FOUND\r\nContent-Type: application/json\r\nContent-Length: {}\r\n\r\n{}", not_found.len(), not_found)
            }
        }
    };
    
    let _ = stream.write(response.as_bytes());
    let _ = stream.flush();
}

// ============================================================================
// C ABI for Component Rendering
// ============================================================================

#[no_mangle]
pub extern "C" fn wc_render_component(name: *const i8, props_json: *const i8) -> *mut i8 {
    let name = unsafe { std::ffi::CStr::from_ptr(name).to_string_lossy().into_owned() };
    let component = UIComponent::new(&name);
    let html = component.render();
    let c_str = std::ffi::CString::new(html).unwrap();
    c_str.into_raw()
}

#[no_mangle]
pub extern "C" fn wc_vnode_render(tag: *const i8, content: *const i8) -> *mut i8 {
    let tag = unsafe { std::ffi::CStr::from_ptr(tag).to_string_lossy().into_owned() };
    let content = unsafe { std::ffi::CStr::from_ptr(content).to_string_lossy().into_owned() };
    let html = VNode::element(&tag).child(VNode::text(&content)).build().render();
    let c_str = std::ffi::CString::new(html).unwrap();
    c_str.into_raw()
}

