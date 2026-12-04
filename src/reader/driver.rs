use quick_xml::{
    Reader,
    escape::EscapeError,
    events::{BytesText, Event, attributes::Attribute},
};
use std::{borrow::Cow, io::BufRead};
use std::path::{Component, Path, PathBuf};
use std::string::FromUtf8Error;

#[macro_export]
macro_rules! xml_read_loop {
    ($reader:ident $(,$pat:pat => $result:expr)+ $(,)?) => {
        let mut buf = Vec::new();
        let mut stash = None;
        loop {
            use $crate::reader::driver::ReadEventCoalesced as _;
            let ev = match $reader.read_event_coalesced(&mut buf, &mut stash) {
                Ok(v) => v,
                Err(e) => panic!("Error at position {}: {e:?}", $reader.buffer_position()),
            };

            match ev {
                $($pat => $result,)+
                _ => (),
            }

            buf.clear();
        }
    };
}

pub(crate) use crate::xml_read_loop;

#[macro_export]
macro_rules! set_string_from_xml {
    ($self:ident, $e:ident, $attr:ident, $xml_attr:expr) => {{
        if let Some(v) = get_attribute($e, $xml_attr) {
            $self.$attr.set_value_string(v);
        }
    }};
}

pub(crate) use crate::set_string_from_xml;

pub(crate) fn normalize_path(path: &str) -> PathBuf {
    let path = Path::new(path);
    let mut components = path.components().peekable();
    let mut ret = if let Some(c @ Component::Prefix(..)) = components.peek().cloned() {
        components.next();
        PathBuf::from(c.as_os_str())
    } else {
        PathBuf::new()
    };

    for component in components {
        match component {
            Component::Prefix(..) => unreachable!(),
            Component::RootDir => {
                ret.push(component.as_os_str());
            }
            Component::CurDir => {}
            Component::ParentDir => {
                ret.pop();
            }
            Component::Normal(c) => {
                ret.push(c);
            }
        }
    }
    ret
}

#[inline]
pub(crate) fn join_paths(base_path: &str, target: &str) -> String {
    match target.split_once('/') {
        Some(("", target)) => normalize_path_to_str(target),
        _ => normalize_path_to_str(&format!("{}/{}", base_path, target)),
    }
}

#[inline]
pub(crate) fn normalize_path_to_str(path: &str) -> String {
    let ret = normalize_path(path);
    ret.to_str().unwrap_or("").replace('\\', "/")
}

#[inline]
pub(crate) fn get_attribute(e: &quick_xml::events::BytesStart<'_>, key: &str) -> Option<String> {
    e.attributes()
        .with_checks(false)
        .find_map(|attr| match attr {
            Ok(ref attr) if attr.key.into_inner() == key => {
                Some(get_attribute_value(attr).unwrap())
            }
            _ => None,
        })
}

#[inline]
pub(crate) fn get_attribute_value(attr: &Attribute) -> Result<String, FromUtf8Error> {
    Ok(attr.value.to_string())
}

pub(crate) trait BytesTextCompat {
    fn unescape(&self) -> Result<Cow<'_, str>, EscapeError>;
}

impl BytesTextCompat for BytesText<'_> {
    fn unescape(&self) -> Result<Cow<'_, str>, EscapeError> {
        quick_xml::escape::unescape(self)
    }
}

/// quick-xml >= 0.38 splits `a &amp; b` into Text, GeneralRef and Text events.
/// This merges such a run back into one Text event holding the raw (still escaped)
/// source text, which is what quick-xml 0.37 produced.
pub trait ReadEventCoalesced {
    fn read_event_coalesced<'b>(
        &mut self,
        buf: &'b mut Vec<u8>,
        stash: &mut Option<Event<'static>>,
    ) -> quick_xml::Result<Event<'b>>;
}

impl<R: BufRead> ReadEventCoalesced for Reader<R> {
    fn read_event_coalesced<'b>(
        &mut self,
        buf: &'b mut Vec<u8>,
        stash: &mut Option<Event<'static>>,
    ) -> quick_xml::Result<Event<'b>> {
        if let Some(ev) = stash.take() {
            return Ok(ev);
        }
        let mut text = String::new();
        match self.read_event_into(buf)? {
            Event::Text(t) => text.push_str(&t),
            Event::GeneralRef(r) => push_ref(&mut text, &r),
            other => return Ok(other),
        }
        let mut scratch = Vec::new();
        loop {
            match self.read_event_into(&mut scratch)? {
                Event::Text(t) => text.push_str(&t),
                Event::GeneralRef(r) => push_ref(&mut text, &r),
                other => {
                    *stash = Some(other.into_owned());
                    return Ok(Event::Text(BytesText::from_escaped(text)));
                }
            }
            scratch.clear();
        }
    }
}

fn push_ref(text: &mut String, name: &str) {
    text.push('&');
    text.push_str(name);
    text.push(';');
}
