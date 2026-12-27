use std::ffi::CString;
use std::os::fd::OwnedFd;
use std::sync::{Arc, Mutex};

use smithay_client_toolkit::reexports::client::{
    Connection, Proxy,
    backend::{
        Backend, ObjectData, ObjectId,
        protocol::{AllowNull, Argument, ArgumentType, Interface, Message, MessageDesc},
    },
    globals::GlobalList,
};

static KDE_OUTPUT_ORDER_V1_REQUESTS: &[MessageDesc] = &[MessageDesc {
    name: "destroy",
    signature: &[],
    since: 1,
    is_destructor: true,
    child_interface: None,
    arg_interfaces: &[],
}];

static KDE_OUTPUT_ORDER_V1_EVENTS: &[MessageDesc] = &[
    MessageDesc {
        name: "output",
        signature: &[ArgumentType::Str(AllowNull::No)],
        since: 1,
        is_destructor: false,
        child_interface: None,
        arg_interfaces: &[],
    },
    MessageDesc {
        name: "done",
        signature: &[],
        since: 1,
        is_destructor: false,
        child_interface: None,
        arg_interfaces: &[],
    },
];

static KDE_OUTPUT_ORDER_V1_INTERFACE: Interface = Interface {
    name: "kde_output_order_v1",
    version: 1,
    requests: KDE_OUTPUT_ORDER_V1_REQUESTS,
    events: KDE_OUTPUT_ORDER_V1_EVENTS,
    c_ptr: None,
};

#[derive(Default)]
pub(super) struct KdeOutputOrderShared {
    staging: Vec<String>,
    pub(super) committed: Vec<String>,
    pub(super) generation: u64,
}

struct KdeOutputOrderObjectData {
    shared: Arc<Mutex<KdeOutputOrderShared>>,
}

impl ObjectData for KdeOutputOrderObjectData {
    fn event(
        self: Arc<Self>,
        _backend: &Backend,
        msg: Message<ObjectId, OwnedFd>,
    ) -> Option<Arc<dyn ObjectData>> {
        match msg.opcode {
            0 => {
                // kde_output_order_v1::output(output_name: string)
                if let Some(Argument::Str(Some(cstr))) = msg.args.first() {
                    if let Ok(name) = cstr.to_str() {
                        if let Ok(mut guard) = self.shared.lock() {
                            guard.staging.push(name.to_string());
                        }
                    }
                }
            }
            1 => {
                // kde_output_order_v1::done()
                if let Ok(mut guard) = self.shared.lock() {
                    let next = std::mem::take(&mut guard.staging);
                    if !next.is_empty() {
                        guard.committed = next;
                        guard.generation = guard.generation.wrapping_add(1);
                    }
                }
            }
            _ => {}
        }
        None
    }

    fn destroyed(&self, _object_id: ObjectId) {}
}

pub(super) fn bind_kde_output_order(
    conn: &Connection,
    globals: &GlobalList,
) -> Option<(ObjectId, Arc<Mutex<KdeOutputOrderShared>>)> {
    let global = globals
        .contents()
        .clone_list()
        .into_iter()
        .find(|g| g.interface == "kde_output_order_v1")?;

    let shared = Arc::new(Mutex::new(KdeOutputOrderShared::default()));
    let obj_data: Arc<dyn ObjectData> = Arc::new(KdeOutputOrderObjectData {
        shared: Arc::clone(&shared),
    });

    let iface_name = CString::new("kde_output_order_v1").ok()?;
    let registry_id = globals.registry().id();
    let msg = Message {
        sender_id: registry_id,
        opcode: 0, // wl_registry::bind
        args: [
            Argument::Uint(global.name),
            Argument::Str(Some(Box::new(iface_name))),
            Argument::Uint(global.version.min(1)),
            Argument::NewId(ObjectId::null()),
        ]
        .into_iter()
        .collect(),
    };

    let obj_id = conn
        .backend()
        .send_request(msg, Some(obj_data), Some((&KDE_OUTPUT_ORDER_V1_INTERFACE, 1)))
        .ok()?;
    Some((obj_id, shared))
}
