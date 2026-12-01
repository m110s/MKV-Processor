// sidebar/components/file_entry.rs
// GObject subclass for file browser items (replaces TreeStore rows)

use gtk4::glib;
use gtk4::subclass::prelude::*;

mod imp {
    use gtk4::glib;
    use gtk4::subclass::prelude::*;
    use std::cell::RefCell;

    #[derive(Default, Debug)]
    pub struct FileEntry {
        pub icon_name: RefCell<String>,
        pub filename: RefCell<String>,
        pub full_path: RefCell<String>,
        pub size_info: RefCell<String>,
        pub is_directory: RefCell<bool>,
        /// Rezultat pretrage: folder stavke u odnosu na folder pretrage ("Serija › Season 1")
        pub location: RefCell<String>,
    }

    #[glib::object_subclass]
    impl ObjectSubclass for FileEntry {
        const NAME: &'static str = "MkvFileEntry";
        type Type = super::FileEntry;
        type ParentType = glib::Object;
    }

    impl ObjectImpl for FileEntry {}
}

glib::wrapper! {
    pub struct FileEntry(ObjectSubclass<imp::FileEntry>);
}

impl FileEntry {
    pub fn new(icon_name: &str, filename: &str, full_path: &str, size_info: &str, is_directory: bool) -> Self {
        let obj: Self = glib::Object::new();
        *obj.imp().icon_name.borrow_mut() = icon_name.to_string();
        *obj.imp().filename.borrow_mut() = filename.to_string();
        *obj.imp().full_path.borrow_mut() = full_path.to_string();
        *obj.imp().size_info.borrow_mut() = size_info.to_string();
        *obj.imp().is_directory.borrow_mut() = is_directory;
        obj
    }

    pub fn icon_name(&self) -> String { self.imp().icon_name.borrow().clone() }
    pub fn filename(&self) -> String { self.imp().filename.borrow().clone() }
    pub fn full_path(&self) -> String { self.imp().full_path.borrow().clone() }
    pub fn size_info(&self) -> String { self.imp().size_info.borrow().clone() }
    pub fn is_directory(&self) -> bool { *self.imp().is_directory.borrow() }
    pub fn location(&self) -> String { self.imp().location.borrow().clone() }
    pub fn set_location(&self, location: &str) { *self.imp().location.borrow_mut() = location.to_string(); }
}
