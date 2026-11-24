pub mod duration;
mod object_ref;
mod object_type;
mod time_window;

pub use duration::PositiveDuration;
pub use duration::StrictlyPositiveDuration;
pub use object_ref::ObjectRef;
pub use object_type::ObjectType;
pub use schema_primitives::BoundingBox;
pub use schema_primitives::Identifier;
pub use schema_primitives::NonBlankString;
pub use time_window::TimeWindow;

/// This trait should be implemented by all struct that represents an OSRD type.
pub trait OSRDTyped {
    fn get_type() -> ObjectType;
}

/// This trait should be implemented by all OSRD objects that can be identified.
pub trait OSRDIdentified {
    fn get_id(&self) -> &String;
}

/// This trait is used for all object that can be typed and identified.
/// It allows to get an `ObjectRef` from it.
pub trait OSRDObject: OSRDIdentified {
    fn get_type(&self) -> ObjectType;
    fn get_ref(&self) -> ObjectRef {
        ObjectRef::new(self.get_type(), self.get_id())
    }
}

impl<T: OSRDIdentified + OSRDTyped> OSRDObject for T {
    fn get_type(&self) -> ObjectType {
        T::get_type()
    }
}
