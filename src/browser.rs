use super::*;
use std::{cell::RefCell, rc::Rc};
use wasm_bindgen::{JsCast, prelude::*};
use web_sys::{
    Event, EventTarget, HtmlCanvasElement, HtmlDialogElement, HtmlElement, HtmlInputElement,
    HtmlSelectElement, KeyboardEvent, PointerEvent,
};

use dynamics::{Controls, DT};
use game::*;
mod render;

fn window() -> web_sys::Window {
    web_sys::window().unwrap()
}
fn doc() -> web_sys::Document {
    window().document().unwrap()
}
fn el(id: &str) -> HtmlElement {
    doc().get_element_by_id(id).unwrap().unchecked_into()
}
fn input(id: &str) -> HtmlInputElement {
    el(id).unchecked_into()
}
fn select(id: &str) -> HtmlSelectElement {
    el(id).unchecked_into()
}
fn modal(id: &str) -> HtmlDialogElement {
    el(id).unchecked_into()
}
fn text(id: &str, s: &str) {
    el(id).set_text_content(Some(s));
}
fn options(id: &str, values: &[&str]) {
    let s = select(id);
    s.set_length(0);
    for value in values {
        let option = doc().create_element("option").unwrap();
        option.set_text_content(Some(value));
        s.append_child(&option).unwrap();
    }
}
fn now() -> f64 {
    window().performance().unwrap().now()
}
fn listen(target: &EventTarget, name: &str, f: impl FnMut(Event) + 'static) {
    let cb = Closure::<dyn FnMut(Event)>::new(f);
    target
        .add_event_listener_with_callback(name, cb.as_ref().unchecked_ref())
        .unwrap();
    cb.forget();
}
mod play;
use play::App;
#[wasm_bindgen(start)]
pub fn start() {
    play::launch();
}
