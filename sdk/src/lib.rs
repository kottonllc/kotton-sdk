// SPDX-License-Identifier: Apache-2.0
//! The Kotton app kit: what an app that runs as a WebAssembly component builds against.
//!
//! ```toml
//! [lib]
//! crate-type = ["cdylib"]
//!
//! [dependencies]
//! kotton-sdk = { git = "https://github.com/kottonllc/kotton-sdk", features = ["dioxus"] }
//! ```
//!
//! Hand [`app!`] a component and it implements every export:
//!
//! ```rust,ignore
//! use kotton_sdk::prelude::*;
//!
//! #[component]
//! fn App() -> Element {
//!     rsx! { p { "hello" } }
//! }
//!
//! kotton_sdk::app!(App);
//! ```
//!
//! Or implement [`Guest`] yourself and call [`export_app!`].
//!
//! Build with `cargo build --target wasm32-wasip2 --release`.

/// The generated bindings. Public because [`export_app!`] names them from the app's
/// crate; use the modules below instead.
#[doc(hidden)]
#[allow(clippy::all, warnings)]
pub mod _generated {
    #[cfg(not(feature = "desk"))]
    wit_bindgen::generate!({
        path: "wit",
        world: "app",
        pub_export_macro: true,
    });

    #[cfg(feature = "desk")]
    wit_bindgen::generate!({
        path: "wit",
        world: "desk",
        pub_export_macro: true,
    });
}

/// The exports the host calls. Both worlds declare the same ones.
pub use _generated::Guest;

/// Export a type implementing [`Guest`] as the app. Call it once, at the crate root.
///
/// ```rust,ignore
/// kotton_sdk::export_app!(MyApp);
/// ```
#[macro_export]
macro_rules! export_app {
    ($T:ident) => {
        $crate::_generated::export!($T with_types_in $crate::_generated);
    };
}

/// File access inside a directory the host handed over.
///
/// [`preopens`](fs::preopens) returns one [`Directory`](fs::Directory) for each place this app
/// was granted in each of the person's drives, and files are addressed relative to one of
/// those. An app that was granted nothing gets an empty list.
///
/// ```rust,ignore
/// let Some(notes) = kotton_sdk::fs::preopens().into_iter().next() else {
///     return Ok(()); // granted no file access
/// };
/// let body = kotton_sdk::fs::read_all(&notes, "todo.md", 64 * 1024)?;
/// if notes.writable() {
///     notes.write("todo.md", &body)?;
/// }
/// ```
///
/// # The person's drives
///
/// A person can have several drives, and an app can hold a directory in each. Every call acts
/// on the drive of the directory it is made on, and on no other. A directory is the only name
/// a drive has here: there is no id or number to keep, and the drive's own name can change.
///
/// [`drives`](fs::drives) returns the directories that are the whole of a drive, each with what
/// that drive is. A folder or a file the app was granted is in [`preopens`](fs::preopens) alone.
///
/// ```rust,no_run
/// use kotton_sdk::fs::{self, Directory, DriveFacts, KeeperKind};
///
/// /// One line for each drive, and the directory to open when it is chosen.
/// fn places() -> Vec<(Directory, String)> {
///     let line = |drive: DriveFacts| {
///         let kept = match (drive.kept_by, drive.keeper) {
///             (KeeperKind::ThisDevice, _) => "on this device".to_owned(),
///             (_, Some(keeper)) => format!("by {keeper}"),
///             (KeeperKind::OwnComputer, None) => "by a computer of yours".to_owned(),
///             (KeeperKind::Host, None) => "by a host".to_owned(),
///         };
///         format!("{}: kept {kept}, copies: {}", drive.name, drive.copies)
///     };
///     let drives = fs::drives().into_iter();
///     drives.map(|(dir, drive)| (dir, line(drive))).collect()
/// }
///
/// // In `Guest::on_message`, which `app!` leaves empty.
/// fn on_message(msg: &str) -> Option<Vec<(Directory, String)>> {
///     fs::drives_changed(msg).then(places)
/// }
/// ```
///
/// An app that holds every drive to write can also list the person's drives that are not added
/// on this device, with [`available_drives`](fs::available_drives). Such a drive has no
/// directory, so it goes by a number until it is added.
///
/// ```rust,no_run
/// use kotton_sdk::fs;
///
/// /// The number to ask with, and one line, for each drive that can be added.
/// fn waiting() -> Vec<(u32, String)> {
///     let line = |name: String, keeper: Option<String>| match keeper {
///         Some(keeper) => format!("{name}: by {keeper}"),
///         None => name,
///     };
///     let waiting = fs::available_drives().into_iter();
///     waiting.map(|w| (w.drive, line(w.name, w.keeper))).collect()
/// }
///
/// // Called as the person clicks one of those lines.
/// fn clicked(drive: u32) -> Result<(), String> {
///     fs::ask_add_drive(drive)
/// }
/// ```
///
/// # Deleted files
///
/// A deleted file is kept for thirty days, and so is one that
/// [`replace_file`](fs::Directory::replace_file) wrote over.
/// [`list_deleted`](fs::Directory::list_deleted) is answered only by a handle that reads
/// the whole of its drive, and [`put_back`](fs::Directory::put_back) and
/// [`delete_now`](fs::Directory::delete_now) only by one that reads and writes it. Any
/// other answers `Err("permission denied: ...")`, whatever was deleted. Each acts on the
/// files deleted from its own drive alone.
///
/// ```rust,ignore
/// use kotton_sdk::fs::PutBackAsk;
///
/// tree.replace_file("todo.md", b"new")?; // what was there is kept
/// tree.delete_dir("old")?; // each file in it is kept
///
/// let deleted = tree.list_deleted(None, 10)?; // newest first
/// let asks: Vec<PutBackAsk> = deleted
///     .into_iter()
///     .map(|file| PutBackAsk { id: file.id, other_name: None })
///     .collect();
/// let left = tree.put_back(&asks)?; // the ids it left deleted: still kept
///
/// // For good, and only what the person chose. There is no way back.
/// tree.delete_now(&[chosen_id])?; // an id no longer kept is passed over
/// ```
///
/// # Copying in and out
///
/// [`import_into`](fs::import_into) copies in files from the person's computer, and
/// [`export_copy`](fs::export_copy) saves copies out to it. The person picks where in the
/// computer's own dialog, and the app is never told where that was. An app has one
/// transfer at a time, and [`transfer`](fs::transfer) says how it stands.
///
/// ```rust,ignore
/// use kotton_sdk::fs::{self, TransferState};
///
/// // In answer to a click. `Ok` says only that the ask was taken.
/// fs::import_into(&tree, "notes")?;
///
/// // In `Guest::on_message`, which `app!` leaves empty.
/// if fs::transfer_changed(&msg) {
///     let line = match fs::transfer().map(|t| t.state) {
///         None | Some(TransferState::Choosing) => String::new(),
///         Some(TransferState::Running(files)) => format!("Copying {files} files"),
///         Some(TransferState::Over(end)) => match end.refused {
///             Some(why) => why,
///             None if end.cut_short => "The copy was cut short".to_owned(),
///             None if !end.picked => String::new(),
///             None => format!("{} copied, {} left out", end.copied, end.left_out_count),
///         },
///     };
/// }
/// ```
///
/// # Copying and moving between drives
///
/// [`copy_to`](fs::copy_to) and [`move_to`](fs::move_to) take a file or a folder from one drive
/// to another. No dialog opens, and nothing passes through the app. Each is the app's one
/// transfer, told by [`transfer`](fs::transfer), and [`stop_transfer`](fs::stop_transfer) stops
/// it.
///
/// ```rust,no_run
/// use kotton_sdk::fs::{self, Directory, TransferDirection, TransferState};
///
/// // In answer to a click. `Ok` says only that the ask was taken.
/// fn on_click(from: &Directory, to: &Directory) -> Result<(), String> {
///     fs::move_to(from, "letters", to, "")
/// }
///
/// // When `fs::transfer_changed` says so: what to tell the person of a move that is over.
/// fn moved() -> Option<String> {
///     let transfer = fs::transfer()?;
///     let TransferState::Over(end) = transfer.state else {
///         return None;
///     };
///     if transfer.direction != TransferDirection::MovingAcross {
///         return None;
///     }
///     Some(match (end.refused, end.kept_as) {
///         (Some(why), _) => why,
///         (None, Some(name)) if end.removed => format!("Moved, as {name}"),
///         (None, Some(name)) => format!("Copied as {name}, and still where it was"),
///         (None, None) => "Nothing was moved".to_owned(),
///     })
/// }
/// ```
///
/// # Opening a file in another program
///
/// [`open_outside`](fs::open_outside) asks that one file be opened in the computer's own
/// program for its kind, and what that program saves is brought back to the file. The person
/// is asked each time, on Kotton's own card. The app is never told which program it was, or
/// where on the computer the copy is.
///
/// While the file is open there, it is a readable file on the computer. Kotton removes that
/// copy when the open ends, and when it locks. The copy can stay after a lock if the power is
/// lost, or, on Windows, if the program still holds the file. Before Kotton locks or quits it
/// looks at the copy once more and brings back a save that has finished. One still being
/// written then is not brought back.
///
/// [`OutsideState::Saving`](fs::OutsideState::Saving) is an open file with a save coming in: the
/// copy has changed, and the file does not have the change yet. It goes back to
/// [`OutsideState::Open`](fs::OutsideState::Open) when the save is in, and stays while saves come
/// faster than they can be brought back. An app with nothing to show for it treats it as `Open`.
///
/// No computer says when a program is done with a file, so give the person a way to say it,
/// and call [`close_outside`](fs::close_outside) then.
///
/// ```rust,no_run
/// use kotton_sdk::fs::{self, Directory, OutsideState};
///
/// // Once, after the app starts: what to tell the person, if anything.
/// fn on_start(folder: &Directory) -> Option<&'static str> {
///     fs::outside_cut_short(folder)
///         .then_some("A file open in another program was closed. What was saved there afterwards did not come back.")
/// }
///
/// // In answer to a click. `Ok` says only that the ask was taken.
/// fn on_click(folder: &Directory) -> Result<(), String> {
///     fs::open_outside(folder, "letters/rent.docx")
/// }
///
/// // In `Guest::on_message`, which `app!` leaves empty: one line for each file.
/// fn on_message(folder: &Directory, msg: &str) -> Vec<String> {
///     if !fs::outside_changed(msg) {
///         return Vec::new();
///     }
///     let files = fs::outside_status(folder).into_iter();
///     files
///         .map(|file| {
///             let line = match file.state {
///                 OutsideState::Asking => "waiting for your answer",
///                 OutsideState::NotOpened => "not opened",
///                 OutsideState::Open => "open in another program",
///                 // Or treat it as `Open`: `OutsideState::Open | OutsideState::Saving`.
///                 OutsideState::Saving => "open in another program, and a save is coming in",
///                 OutsideState::Closed => "closed, and the copy is removed",
///                 OutsideState::NotRemoved => "closed, and the copy is still on the computer",
///             };
///             match file.trouble {
///                 Some(why) => format!("{}: {line}. {why}", file.path),
///                 None => format!("{}: {line}", file.path),
///             }
///         })
///         .collect()
/// }
/// ```
pub mod fs {
    pub use super::_generated::kotton::app::files::{
        preopens, AvailableDrive, DeletedEntry, DirEntry, Directory, DriveFacts, KeeperKind,
        LeftOut, LeftOutReason, OutsideFile, OutsideState, PutBackAsk, Transfer, TransferDirection,
        TransferOutcome, TransferState,
    };

    use super::_generated::kotton::app::files::transfer_status;
    use core::cell::RefCell;

    /// The most bytes one [`Directory::read`] may ask for.
    pub const READ_MAX: u32 = 4 * 1024 * 1024;

    /// The most entries one [`Directory::list_entries`] or [`Directory::list_deleted`]
    /// may ask for.
    pub const LIST_MAX: u32 = 1024;

    /// The most asks one [`Directory::put_back`] may carry, and the most ids one
    /// [`Directory::delete_now`] may.
    pub const DELETED_MAX: usize = 1024;

    /// The most bytes a path may be.
    pub const PATH_MAX: usize = 4096;

    /// The drives this app holds the whole of: a directory on each, with what [`drive`] says of
    /// it. Empty if it holds none.
    ///
    /// A directory on a folder or a file, the file the app was opened on among them, is not a
    /// drive and is not here. [`preopens`] has every directory the app holds.
    ///
    /// They come in the order the drives came to this device, so the first stays first as
    /// drives are made. Each call gives new handles, and one taken earlier goes on being of its
    /// drive.
    pub fn drives() -> Vec<(Directory, DriveFacts)> {
        whole_drives(preopens(), drive)
    }

    /// What the drive of `dir` is: the person's name for it, who keeps it, the keeper's name if
    /// it was given one, and how many places hold all of it. `None` if `dir` is less than the
    /// whole of its drive.
    ///
    /// Ask each time rather than keep the answer. A drive can be renamed, or be kept elsewhere,
    /// and [`drives_changed`] says when.
    pub fn drive(dir: &Directory) -> Option<DriveFacts> {
        dir.drive()
    }

    /// The whole frame the host sends when a drive this app holds is made, renamed or removed,
    /// when what [`drive`] tells of one has changed, or when what [`available_drives`] answers
    /// has.
    pub const DRIVES_CHANGED_FRAME: &str = r#"{"kind":"kotton:drives-changed","body":null}"#;

    /// Whether an `on_message` string says this app's drives have changed. If so, ask
    /// [`drives`] again, and [`preopens`] and [`available_drives`] if the app uses them.
    pub fn drives_changed(msg: &str) -> bool {
        msg == DRIVES_CHANGED_FRAME
    }

    /// Ask Kotton to show its own card for making a drive. The app gives nothing: the person
    /// types the name on Kotton's card. `Ok` says only that the ask was taken. The app is told
    /// nothing of the card, and [`drives_changed`] says when a drive it holds is made.
    ///
    /// Served only in answer to a click, a pointer release, or Enter or Space in this app's
    /// window, once in a call, to an app that holds every drive to write.
    pub fn ask_new_drive() -> Result<(), String> {
        super::_generated::kotton::app::files::ask_new_drive()
    }

    /// Ask Kotton to show its own card for the drive of `dir`. The app gives nothing more.
    /// `Ok` says only that the ask was taken. The app is told nothing of the card, and
    /// [`drives_changed`] says when a drive it holds is renamed.
    ///
    /// Served as [`ask_new_drive`] is, in answer to a click, a pointer release, or Enter or
    /// Space, but for a handle that writes the whole of a drive this device keeps or a host
    /// keeps. On the card of one a host keeps the person may eject it from this device: it is
    /// then no longer among [`drives`], and is among [`available_drives`].
    pub fn ask_drive_settings(dir: &Directory) -> Result<(), String> {
        dir.ask_drive_settings()
    }

    /// The person's drives that are not added on this device: the number [`ask_add_drive`]
    /// takes for each, the person's name for it, who keeps it, and the keeper's name if it was
    /// given one. The number is good for as long as this app runs.
    ///
    /// Empty if there are none, and for an app that does not hold every drive to write, one
    /// that holds a single drive among them. It needs no click. [`drives_changed`] says when to
    /// ask again.
    pub fn available_drives() -> Vec<AvailableDrive> {
        super::_generated::kotton::app::files::available_drives()
    }

    /// Ask Kotton to show its own card for adding a drive that [`available_drives`] named by
    /// `drive`. The app gives nothing more: the person says on Kotton's card how much of it
    /// this device keeps. `Ok` says only that the ask was taken. The app is told nothing of the
    /// card, and [`drives_changed`] says when its drives have changed. A drive that is added is
    /// among [`drives`] from then on, before its files have arrived.
    ///
    /// Served as [`ask_new_drive`] is, in answer to a click, a pointer release, or Enter or
    /// Space.
    pub fn ask_add_drive(drive: u32) -> Result<(), String> {
        super::_generated::kotton::app::files::ask_add_drive(drive)
    }

    /// Read the whole of the file at `path`, if it is at most `at_most` bytes.
    ///
    /// The file is read in ranges of up to [`READ_MAX`]. A larger file is an `Err`, and
    /// no more than one byte past `at_most` is read to find that out. If the file changes
    /// between ranges, the result can mix old and new bytes, and no error says so.
    ///
    /// A refusal from Kotton comes back as it was given and begins `over the limit: `;
    /// the kit's own "larger than" error does not.
    pub fn read_all(dir: &Directory, path: &str, at_most: u64) -> Result<Vec<u8>, String> {
        read_ranges(at_most, |offset, length| dir.read(path, offset, length))
    }

    /// List every immediate child of the folder at `path`, in the order of the bytes of
    /// their names.
    ///
    /// The folder is listed in pages of [`LIST_MAX`]. The result holds every entry, so
    /// its size is the folder's, with no cap. If the folder changes meanwhile, no entry
    /// comes twice, and a name made at or before the last one returned can be missed.
    pub fn list_all(dir: &Directory, path: &str) -> Result<Vec<DirEntry>, String> {
        list_pages(
            |after| dir.list_entries(path, after, LIST_MAX),
            |entry| &entry.name,
        )
    }

    /// List every file deleted from the drive of `dir` and still kept, newest first.
    /// A file deleted, put back or let go while the pages are read can be missed or
    /// seen twice.
    ///
    /// Answered only by a handle that reads the whole of its drive. Any other answers
    /// `Err("permission denied: ...")`, whatever was deleted.
    ///
    /// The files are listed in pages of [`LIST_MAX`], with no cap on the whole. If the
    /// last file of a page is no longer kept when the next is asked for, the answer is
    /// `Err("not found")`, and listing again starts over.
    pub fn list_all_deleted(dir: &Directory) -> Result<Vec<DeletedEntry>, String> {
        list_pages(|after| dir.list_deleted(after, LIST_MAX), |file| &file.id)
    }

    /// Ask that files the person picks on their computer be copied into `folder`.
    ///
    /// Answers at once, and [`transfer`] tells the rest. A name that is taken is kept, and
    /// the file that comes in is `name (2)`. A link or a folder is left out.
    ///
    /// Needs a handle that writes, and is served only in answer to a click, a pointer
    /// release or a key in this app's window. An ask at any other time, a second one in the
    /// same call, and one while a transfer of this app's is not over each answer an `Err`,
    /// and no dialog opens.
    pub fn import_into(dir: &Directory, folder: &str) -> Result<(), String> {
        dir.import_into(folder)
    }

    /// Ask that copies of the files at `paths` be saved into a folder the person picks on
    /// their computer.
    ///
    /// Answers at once, and [`transfer`] tells the rest. Nothing is written over: where a
    /// name is taken, the copy is `name (2)`. A folder is left out.
    ///
    /// Served only when [`import_into`] would be, but the handle need not write. At most
    /// 1024 paths, and 262144 bytes of them.
    pub fn export_copy(dir: &Directory, paths: &[String]) -> Result<(), String> {
        dir.export_copy(paths)
    }

    /// The file or folder at `path`, beneath `dir`, is called `name` in the folder it is in.
    /// Its contents are not written again.
    ///
    /// An `Err` is as the contract gives it: `not found`, `already exists`, or
    /// `permission denied: ...`.
    pub fn rename(dir: &Directory, path: &str, name: &str) -> Result<(), String> {
        dir.rename(path, name)
    }

    /// Copy the file or folder at `path`, beneath `dir`, into `folder` beneath `to`, a directory
    /// of another drive. A folder goes with everything in it.
    ///
    /// Answers at once, and [`transfer`] tells the rest, as [`TransferDirection::CopyingAcross`].
    /// Nothing is written over: where the name is taken, what comes in is `name (2)`, and
    /// [`TransferOutcome::kept_as`] is the name it has there.
    ///
    /// Served only when [`export_copy`] would be, and `to` must write `folder`. An `Err` if both
    /// directories are of one drive.
    pub fn copy_to(
        dir: &Directory,
        path: &str,
        to: &Directory,
        folder: &str,
    ) -> Result<(), String> {
        dir.copy_to(path, to, folder)
    }

    /// [`copy_to`], and then the file or folder is deleted from `dir`, once the other drive is
    /// checked to hold the whole of it. [`transfer`] tells of it as
    /// [`TransferDirection::MovingAcross`].
    ///
    /// Needs `dir` to write `path` too. If the thing changed meanwhile it stays, and
    /// [`TransferOutcome::removed`] is false: the move ended as a copy.
    pub fn move_to(
        dir: &Directory,
        path: &str,
        to: &Directory,
        folder: &str,
    ) -> Result<(), String> {
        dir.move_to(path, to, folder)
    }

    /// Stop this app's transfer between drives. What it had put in the other drive is taken
    /// back, and nothing is removed from where it was. An `Err` if no [`copy_to`] or
    /// [`move_to`] is running.
    pub fn stop_transfer() -> Result<(), String> {
        super::_generated::kotton::app::files::stop_transfer()
    }

    /// How this app's one transfer stands, or `None` if it has asked for none.
    /// [`TransferState::Over`] is answered until the next ask.
    pub fn transfer() -> Option<Transfer> {
        transfer_status()
    }

    /// The whole frame the host sends when the person has answered the dialog, or a transfer
    /// between drives starts, and again when the transfer is over.
    pub const TRANSFER_CHANGED_FRAME: &str = r#"{"kind":"kotton:transfer-changed","body":null}"#;

    /// Whether an `on_message` string says this app's transfer has changed. If so, ask
    /// [`transfer`] again.
    pub fn transfer_changed(msg: &str) -> bool {
        msg == TRANSFER_CHANGED_FRAME
    }

    /// Ask that the file at `path`, beneath `dir`, be opened in the computer's own program for
    /// its kind, and that what the program saves be brought back to it.
    ///
    /// Answers at once, and [`outside_status`] of the same `dir` tells the rest. The person
    /// is asked each time, on Kotton's own card, and nothing is opened unless they say so.
    ///
    /// Needs a handle that writes, and is served only in answer to a click, a pointer
    /// release or a key in this app's window. An ask at any other time, a second one in the
    /// same call, one for a file that is already open, one for a kind of file Kotton does
    /// not open outside, and one while 8 of this app's files are open or being asked about
    /// each answer an `Err`, and no card is shown.
    pub fn open_outside(dir: &Directory, path: &str) -> Result<(), String> {
        dir.open_outside(path)
    }

    /// Say that the person is done with the file at `path`, opened through `dir`. Its last
    /// save is brought back, and the copy on the computer is removed. An `Err` where the file
    /// is not open outside, or where `dir` may not write.
    ///
    /// [`outside_status`] tells how that went: [`OutsideState::Closed`], or
    /// [`OutsideState::NotRemoved`] where a program is holding the copy.
    pub fn close_outside(dir: &Directory, path: &str) -> Result<(), String> {
        dir.close_outside(path)
    }

    /// How each file stands that this app asked to open through `dir` since it started. A
    /// file asked for through another of its directories is told by that one. One path in two
    /// drives is two files, each told by a directory of its drive. An app
    /// is told of at most 64 in all, and the oldest that is over is dropped first.
    ///
    /// [`OutsideState::Saving`] is [`OutsideState::Open`] with a save coming in. An app that has
    /// nothing to show for it treats the two alike.
    ///
    /// [`OutsideState::NotOpened`] is not [`OutsideState::Closed`]. The first says that no
    /// program was started, and `trouble` says why, in words to show the person. The second
    /// says only that an open ended and the copy on the computer is removed.
    ///
    /// Of each file, `saves` counts what was brought back, `kept_before` says that the
    /// version from before is in Trash, and `beside` is the name an edit was saved under
    /// where the file had changed meanwhile. `trouble` also says why a last save did not go
    /// through.
    pub fn outside_status(dir: &Directory) -> Vec<OutsideFile> {
        dir.outside_status()
    }

    /// Whether a file this app had open outside before it started was closed by a lock, or by
    /// Kotton quitting or stopping. One closed by [`close_outside`], or because a grant of the
    /// app was taken back, is not told of. What the program saved after that end did not come
    /// back.
    ///
    /// `true` the first time the app asks after such an end, at its next start or at a later
    /// one, and `false` after. Where Kotton could not clear its record, a later start may be
    /// told again. It is of all of the app's directories together, whichever is `dir`, and
    /// names no file.
    ///
    /// On `true`, tell the person in one line. There is no need to ask again.
    pub fn outside_cut_short(dir: &Directory) -> bool {
        dir.outside_cut_short()
    }

    /// The whole frame the host sends when anything [`outside_status`] tells has changed.
    pub const OUTSIDE_CHANGED_FRAME: &str = r#"{"kind":"kotton:outside-changed","body":null}"#;

    /// Whether an `on_message` string says a file opened outside has changed. If so, ask
    /// [`outside_status`] again, of each directory a file was opened through.
    pub fn outside_changed(msg: &str) -> bool {
        msg == OUTSIDE_CHANGED_FRAME
    }

    /// What [`drives`] keeps of `dirs`: each that `facts` answers for, in the order given.
    fn whole_drives<D>(
        dirs: Vec<D>,
        facts: impl Fn(&D) -> Option<DriveFacts>,
    ) -> Vec<(D, DriveFacts)> {
        let dirs = dirs.into_iter();
        dirs.filter_map(|dir| facts(&dir).map(|facts| (dir, facts)))
            .collect()
    }

    /// The loop of [`read_all`], over `read(offset, length)`.
    fn read_ranges(
        at_most: u64,
        mut read: impl FnMut(u64, u32) -> Result<Vec<u8>, String>,
    ) -> Result<Vec<u8>, String> {
        let mut data = Vec::new();
        loop {
            let got = data.len() as u64;
            // One byte more than is allowed tells a file at the cap from a larger one.
            let length = (at_most - got).saturating_add(1).min(READ_MAX.into()) as u32;
            let range = read(got, length)?;
            let short = range.len() < length as usize;
            if range.len() as u64 > at_most - got {
                return Err(format!("the file is larger than {at_most} bytes"));
            }
            data.extend(range);
            if short {
                return Ok(data);
            }
        }
    }

    /// The loop of [`list_all`] and [`list_all_deleted`], over `page(after)`, each page of
    /// at most [`LIST_MAX`]. `key` is what the next page is asked for after.
    fn list_pages<T>(
        mut page: impl FnMut(Option<&str>) -> Result<Vec<T>, String>,
        key: impl Fn(&T) -> &str,
    ) -> Result<Vec<T>, String> {
        let mut entries: Vec<T> = Vec::new();
        loop {
            let next = page(entries.last().map(&key))?;
            let short = next.len() < LIST_MAX as usize;
            entries.extend(next);
            if short {
                return Ok(entries);
            }
        }
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        /// The `(offset, length)` of each range asked for, in order.
        type Asked = Vec<(u64, u32)>;

        /// Read a file of `size` bytes, giving the outcome and each range asked for.
        fn read(size: usize, at_most: u64) -> (Result<Vec<u8>, String>, Asked) {
            let file: Vec<u8> = (0..size).map(|i| (i % 251) as u8).collect();
            let mut asked = Vec::new();
            let out = read_ranges(at_most, |offset, length| {
                asked.push((offset, length));
                let from = file.len().min(offset as usize);
                let to = file.len().min(from + length as usize);
                Ok(file[from..to].to_vec())
            });
            if let Ok(data) = &out {
                assert!(*data == file, "the bytes read are not the file's");
            }
            (out, asked)
        }

        const CAP: u64 = READ_MAX as u64;

        #[test]
        fn a_file_of_one_range_takes_one_more_to_end() {
            let (out, asked) = read(CAP as usize, u64::MAX);
            assert!(out.is_ok());
            assert_eq!(asked, [(0, READ_MAX), (CAP, READ_MAX)]);
        }

        #[test]
        fn a_file_a_byte_over_one_range_is_read_in_two() {
            let (out, asked) = read(CAP as usize + 1, u64::MAX);
            assert!(out.is_ok());
            assert_eq!(asked, [(0, READ_MAX), (CAP, READ_MAX)]);
        }

        #[test]
        fn an_empty_file_is_read_once() {
            let (out, asked) = read(0, 0);
            assert_eq!(out, Ok(Vec::new()));
            assert_eq!(asked, [(0, 1)]);
        }

        #[test]
        fn a_file_of_exactly_at_most_is_read() {
            let (out, asked) = read(10, 10);
            assert!(out.is_ok());
            assert_eq!(asked, [(0, 11)]);
        }

        #[test]
        fn a_file_over_at_most_stops_without_a_further_read() {
            let (out, asked) = read(3 * CAP as usize, 10);
            assert!(out.is_err());
            assert_eq!(asked, [(0, 11)]);

            let (out, asked) = read(3 * CAP as usize, CAP);
            assert!(out.is_err());
            assert_eq!(asked, [(0, READ_MAX), (CAP, 1)]);
        }

        /// List a folder of `count` children, giving the outcome and each `after`.
        fn list(count: usize) -> (Vec<String>, Vec<Option<String>>) {
            let names: Vec<String> = (0..count).map(|i| format!("d/{i:05}")).collect();
            let mut asked = Vec::new();
            let out = list_pages(
                |after| {
                    asked.push(after.map(str::to_owned));
                    Ok(names
                        .iter()
                        .filter(|n| after.is_none_or(|a| n.as_str() > a))
                        .take(LIST_MAX as usize)
                        .map(|n| DirEntry {
                            name: n.clone(),
                            is_dir: false,
                            size: 0,
                            modified: None,
                        })
                        .collect())
                },
                |entry| &entry.name,
            );
            let got: Vec<String> = out.unwrap().into_iter().map(|e| e.name).collect();
            assert_eq!(got, names);
            (got, asked)
        }

        #[test]
        fn full_pages_are_followed_until_a_short_one() {
            let page = LIST_MAX as usize;
            let (got, asked) = list(2 * page + 1);
            assert_eq!(
                asked,
                [
                    None,
                    Some(got[page - 1].clone()),
                    Some(got[2 * page - 1].clone()),
                ]
            );
        }

        #[test]
        fn an_empty_folder_is_listed_once() {
            let (_, asked) = list(0);
            assert_eq!(asked, [None]);
        }

        /// Deleted files come newest first, so neither their ids nor their names are in
        /// order, and one name can be there twice.
        #[test]
        fn deleted_files_are_paged_by_id() {
            let page = LIST_MAX as usize;
            let ids: Vec<String> = (0..page + 1).rev().map(|i| format!("id{i}")).collect();
            let mut asked = Vec::new();
            let out = list_pages(
                |after| {
                    asked.push(after.map(str::to_owned));
                    let from = match after {
                        Some(a) => 1 + ids.iter().position(|id| id == a).ok_or("not found")?,
                        None => 0,
                    };
                    let kept = ids[from..].iter().take(page);
                    Ok(kept
                        .map(|id| DeletedEntry {
                            id: id.clone(),
                            name: "todo.md".to_owned(),
                            size: 0,
                            deleted: 0,
                            expires: 0,
                        })
                        .collect())
                },
                |file| &file.id,
            );
            let got: Vec<String> = out.unwrap().into_iter().map(|file| file.id).collect();
            assert_eq!(got, ids);
            assert_eq!(asked, [None, Some(ids[page - 1].clone())]);
        }

        /// The literal is the frame as the host sends it. Any other string is not it, the
        /// same frame spelled differently or carrying a body among them.
        #[test]
        fn a_transfer_frame_is_the_bytes_the_host_sends() {
            assert!(transfer_changed(
                "{\"kind\":\"kotton:transfer-changed\",\"body\":null}"
            ));
            for other in [
                "",
                "{\"kind\":\"kotton:windows-changed\",\"body\":null}",
                "{\"kind\":\"kotton:transfer-changed\",\"body\":1}",
                "{\"kind\": \"kotton:transfer-changed\", \"body\": null}",
                "{\"kind\":\"kotton:transfer-changed\",\"body\":null}\n",
            ] {
                assert!(!transfer_changed(other), "{other:?}");
            }
        }

        /// A file the app was opened on comes first and a granted folder can come between, and
        /// neither answers what its drive is. Each drive keeps its own facts and its place.
        #[test]
        fn drives_answers_whole_drive_handles_only() {
            let facts = |dir: &&str| {
                let name = dir.strip_suffix(":/")?;
                Some(DriveFacts {
                    name: name.to_owned(),
                    kept_by: KeeperKind::ThisDevice,
                    keeper: None,
                    copies: 1,
                })
            };
            let held = vec!["b:/todo.md", "b:/", "c:/notes", "a:/"];
            let got = whole_drives(held, facts).into_iter();
            let got: Vec<_> = got.map(|(dir, facts)| (dir, facts.name)).collect();
            assert_eq!(got, [("b:/", "b".to_owned()), ("a:/", "a".to_owned())]);

            assert!(whole_drives(vec!["b:/todo.md", "c:/notes"], facts).is_empty());
        }

        /// A drive that is not added is told by a number, not by a directory, and that number is
        /// what the ask takes. Nothing else is told of it.
        #[test]
        fn an_available_drive_is_a_number_a_name_and_its_keeper() {
            let _: fn() -> Vec<AvailableDrive> = available_drives;
            let _: fn(u32) -> Result<(), String> = ask_add_drive;
            let one = AvailableDrive {
                drive: 7,
                name: "Photos".to_owned(),
                kept_by: KeeperKind::Host,
                keeper: Some("Harbor".to_owned()),
            };
            // Names every field, so one that is added does not compile until it is looked at.
            let AvailableDrive {
                drive,
                name,
                kept_by,
                keeper,
            } = one;
            let (drive, name, keeper): (u32, String, Option<String>) = (drive, name, keeper);
            assert_eq!((drive, name.as_str()), (7, "Photos"));
            assert!(matches!(kept_by, KeeperKind::Host));
            assert_eq!(keeper.as_deref(), Some("Harbor"));
        }

        /// As for a transfer's frame, and none of the three is taken for another.
        #[test]
        fn a_drives_frame_is_the_bytes_the_host_sends() {
            assert!(drives_changed(
                "{\"kind\":\"kotton:drives-changed\",\"body\":null}"
            ));
            assert!(!transfer_changed(DRIVES_CHANGED_FRAME));
            assert!(!outside_changed(DRIVES_CHANGED_FRAME));
            for other in [
                "",
                TRANSFER_CHANGED_FRAME,
                OUTSIDE_CHANGED_FRAME,
                "{\"kind\":\"kotton:drives-changed\",\"body\":1}",
                "{\"kind\": \"kotton:drives-changed\", \"body\": null}",
                "{\"kind\":\"kotton:drives-changed\",\"body\":null}\n",
            ] {
                assert!(!drives_changed(other), "{other:?}");
            }
        }

        /// As for a transfer's frame, and neither frame is taken for the other.
        #[test]
        fn an_outside_frame_is_the_bytes_the_host_sends() {
            assert!(outside_changed(
                "{\"kind\":\"kotton:outside-changed\",\"body\":null}"
            ));
            assert!(!transfer_changed(OUTSIDE_CHANGED_FRAME));
            for other in [
                "",
                TRANSFER_CHANGED_FRAME,
                "{\"kind\":\"kotton:outside-changed\",\"body\":1}",
                "{\"kind\": \"kotton:outside-changed\", \"body\": null}",
                "{\"kind\":\"kotton:outside-changed\",\"body\":null}\n",
            ] {
                assert!(!outside_changed(other), "{other:?}");
            }
        }
    }

    thread_local! {
        /// The first of the app's directories, kept because each `preopens()` call mints
        /// fresh handles.
        static ROOT: RefCell<Option<Directory>> = const { RefCell::new(None) };
    }

    /// Run one fallible file operation against the first of the app's directories, as
    /// [`with_root`] does.
    ///
    /// An app that holds several uses [`drives`] or [`preopens`] and says which one it means.
    pub fn on_root<T>(f: impl FnOnce(&Directory) -> Result<T, String>) -> Result<T, String> {
        with_root(f)?
    }

    /// Run `f` against the first of the app's directories, or answer `Err` if there is none.
    ///
    /// It is the first of [`preopens`] when this is first called and there is one, a folder or a
    /// file among them, and stays that one until the app ends.
    pub fn with_root<R>(f: impl FnOnce(&Directory) -> R) -> Result<R, String> {
        ROOT.with(|cell| {
            let mut slot = cell.borrow_mut();
            if slot.is_none() {
                *slot = preopens().into_iter().next();
            }
            match slot.as_ref() {
                Some(dir) => Ok(f(dir)),
                None => Err("no file capability was granted to this app".to_owned()),
            }
        })
    }
}

/// The surface an app draws on.
///
/// `on_launch` receives the first [`Surface`](surface::Surface);
/// [`create_surface`](surface::create_surface) asks for another, and may be refused
/// because an instance holds a bounded number. An app using the renderer hands each one
/// to `render::init_vdom`.
///
/// ```rust,ignore
/// fn on_launch(surface: Surface, _args: Vec<(String, String)>) -> Result<(), String> {
///     surface.commit(&[])?; // an empty patch is a no-op
///     Ok(())
/// }
/// ```
pub mod surface {
    pub use super::_generated::kotton::app::surface::{create_surface, Size, Surface, SurfaceRole};
}

/// Launching another installed app, in its own sandbox and under its own grants.
///
/// Needs the `apps.launch` capability in the manifest.
pub mod app {
    pub use super::_generated::kotton::app::apps::{launch, launch_with_args};
}

/// The background, the panels and the window list.
#[cfg(feature = "desk")]
pub mod layer {
    pub use super::_generated::kotton::app::layer_surface::{
        create_background, create_panel, list_windows, raise_window, PanelEdge, Window,
    };
    pub use super::_generated::kotton::app::surface::Size;

    /// The whole frame the host sends when the window list has changed.
    pub const WINDOWS_CHANGED_FRAME: &str = r#"{"kind":"kotton:windows-changed","body":null}"#;

    /// Whether an `on_message` string says the window list has changed. If so, ask
    /// [`list_windows`] again.
    pub fn windows_changed(msg: &str) -> bool {
        msg == WINDOWS_CHANGED_FRAME
    }
}

/// The identity this device holds: read it, and change the name it goes by.
#[cfg(feature = "desk")]
pub mod identity {
    pub use super::_generated::kotton::app::identity::{
        read_identity, set_display_name, Identity, IdentityError,
    };
}

/// The devices and browsers paired to this account. Every function here reads.
///
/// ```rust,ignore
/// for d in kotton_sdk::devices::list_devices()? {
///     // `d.is_this_device` marks the one the person is holding.
/// }
/// ```
#[cfg(feature = "desk")]
pub mod devices {
    pub use super::_generated::kotton::app::devices::{
        list_browsers, list_devices, AdmittedBrowser, PairedDevice,
    };
}

/// The person's roots: what their data is divided into.
///
/// ```rust,ignore
/// for root in kotton_sdk::roots::list_roots()? {
///     let name = root.name();
///     for vault in root.targets() { /* vault.label */ }
/// }
/// ```
#[cfg(feature = "desk")]
pub mod roots {
    pub use super::_generated::kotton::app::roots::{
        list_roots, Keeping, Residency, Root, Target, TargetMember,
    };
}

/// The network this device is on: its relay, its vaults and what it answers to. Every
/// function here reads.
#[cfg(feature = "desk")]
pub mod network {
    pub use super::_generated::kotton::app::network::{
        enrolled_vaults, operated_relays, paired_relay, this_device, DeviceReadout, OperatedRelay,
        Relay, Vault,
    };
}

pub mod look;

#[cfg(feature = "dioxus")]
pub mod render;

#[cfg(feature = "dioxus")]
pub mod state;

#[cfg(feature = "dioxus")]
thread_local! {
    static LAUNCH_ARGS: std::cell::RefCell<Vec<(String, String)>> =
        const { std::cell::RefCell::new(Vec::new()) };
    static LAST_SURFACE_ERROR: std::cell::RefCell<Option<String>> =
        const { std::cell::RefCell::new(None) };
}

/// Store the launch arguments. [`app!`] calls this.
#[cfg(feature = "dioxus")]
#[doc(hidden)]
pub fn set_launch_args(args: Vec<(String, String)>) {
    LAUNCH_ARGS.with(|a| *a.borrow_mut() = args);
}

/// The arguments the app was launched with, or an empty vec before `on_launch`.
#[cfg(feature = "dioxus")]
pub fn launch_args() -> Vec<(String, String)> {
    LAUNCH_ARGS.with(|a| a.borrow().clone())
}

/// Store the reason a patch was rejected. [`app!`] calls this from `on_surface_error`.
#[cfg(feature = "dioxus")]
#[doc(hidden)]
pub fn handle_surface_error(reason: String) {
    eprintln!("[kotton-sdk] surface error: {reason}");
    LAST_SURFACE_ERROR.with(|e| *e.borrow_mut() = Some(reason));
}

/// Take the reason the last patch was rejected, if one was since the last call.
#[cfg(feature = "dioxus")]
pub fn take_last_surface_error() -> Option<String> {
    LAST_SURFACE_ERROR.with(|e| e.borrow_mut().take())
}

/// Export a Dioxus component as the app.
///
/// The component takes no props; it reads its launch arguments with [`launch_args`].
///
/// Input goes to [`render::route_input`], so `onclick` and the other mouse listeners
/// run, and what they write through [`app_state!`] is painted. A listener that reads a
/// field's value or a key (`oninput`, `onkeydown`) is not called: for those, implement
/// [`Guest`] and read the event. An app that saves something when it ends does the same,
/// and saves it in `on_terminate`.
///
/// ```rust,ignore
/// use kotton_sdk::prelude::*;
///
/// #[component]
/// fn App() -> Element {
///     rsx! { div { "Hello Kotton" } }
/// }
///
/// kotton_sdk::app!(App);
/// ```
#[cfg(feature = "dioxus")]
#[macro_export]
macro_rules! app {
    ($Root:ident) => {
        struct _KottonApp;
        impl $crate::Guest for _KottonApp {
            fn on_launch(
                first_surface: $crate::surface::Surface,
                args: Vec<(String, String)>,
            ) -> Result<(), String> {
                let surface = $crate::render::surface_ref(first_surface);
                $crate::set_launch_args(args);
                $crate::render::init_vdom(::std::clone::Clone::clone(&surface), $Root);
                $crate::state::register_rerender(|| $crate::render::rerender());
                $crate::render::commit_component(&surface, $Root);
                Ok(())
            }
            fn on_input(
                surface: &$crate::surface::Surface,
                event: $crate::_generated::kotton::app::surface::InputEvent,
            ) {
                $crate::render::route_input(surface, event);
            }
            fn on_message(_msg: String) -> Result<(), String> {
                Ok(())
            }
            fn on_surface_error(reason: String) {
                $crate::handle_surface_error(reason);
            }
            fn on_terminate() -> Result<(), String> {
                Ok(())
            }
        }
        $crate::export_app!(_KottonApp);
    };
}

/// Declare the app's state type, and the functions that read and write it.
///
/// - `state(f)` reads
/// - `mutate(f)` writes without repainting, for a batch of writes
/// - `update(f)` writes and repaints
///
/// ```rust,ignore
/// use kotton_sdk::prelude::*;
///
/// #[derive(Default)]
/// struct MyState { count: u32 }
///
/// kotton_sdk::app_state!(MyState);
///
/// #[component]
/// fn App() -> Element {
///     let count = state(|s| s.count);
///     rsx! { button { onclick: move |_| update(|s| s.count += 1), "{count}" } }
/// }
/// ```
#[cfg(feature = "dioxus")]
#[macro_export]
macro_rules! app_state {
    ($T:ty) => {
        // An app has one model and many views of it. An instance is one thread, so a
        // thread-local is one copy however many surfaces it draws on; a dioxus
        // `GlobalSignal` would be one copy per virtual DOM.
        ::std::thread_local! {
            static __KOTTON_APP_STATE: ::std::cell::RefCell<$T> =
                ::std::cell::RefCell::new(<$T as ::std::default::Default>::default());
        }

        /// Read state. From a component body this also subscribes the component, so a
        /// later write repaints it.
        #[allow(dead_code)]
        pub(crate) fn state<__R>(f: impl FnOnce(&$T) -> __R) -> __R {
            $crate::render::subscribe_to_state();
            __KOTTON_APP_STATE.with(|__s| f(&__s.borrow()))
        }

        /// Write state without repainting. Call `kotton_sdk::state::rerender()` when the
        /// batch is done.
        #[allow(dead_code)]
        pub(crate) fn mutate(f: impl FnOnce(&mut $T)) {
            __KOTTON_APP_STATE.with(|__s| f(&mut __s.borrow_mut()));
            $crate::render::state_written();
        }

        /// Write state and repaint. Inside an event listener the repaint follows the
        /// listener.
        #[allow(dead_code)]
        pub(crate) fn update(f: impl FnOnce(&mut $T)) {
            __KOTTON_APP_STATE.with(|__s| f(&mut __s.borrow_mut()));
            $crate::render::state_written();
            if !$crate::render::in_event_dispatch() {
                $crate::state::rerender();
            }
        }
    };
}

/// `use kotton_sdk::prelude::*` in app code.
pub mod prelude {
    #[cfg(feature = "desk")]
    pub use crate::identity;
    #[cfg(feature = "dioxus")]
    pub use crate::launch_args;
    #[cfg(feature = "dioxus")]
    pub use crate::render::*;
    pub use crate::{app, fs, surface, Guest};
}
