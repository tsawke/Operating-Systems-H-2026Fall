use core::fmt::Debug;

use align_ext::AlignExt;
use alloc::collections::linked_list::LinkedList;
use ostd::{
    mm::{CachePolicy, Frame, FrameAllocOptions, PAGE_SIZE, PageFlags, PageProperty, Vaddr},
    task::disable_preempt,
};
use riscv::register::scause::Exception;

use crate::{
    error::{Errno, Error, Result},
    mm::VmMapping,
    process::Process,
};

pub struct PageFaultContext<'a> {
    pub perms: PageFlags,
    pub mappings: &'a mut LinkedList<VmMapping>,
    pub process: &'a Process,
    pub vaddr: Vaddr,
    pub fault: Exception,
}

impl PageFaultContext<'_> {
    pub fn missing_page(&self) -> Result<Vaddr> {
        let permission = match self.fault {
            Exception::InstructionPageFault => PageFlags::X,
            Exception::LoadPageFault => PageFlags::R,
            Exception::StorePageFault => PageFlags::W,
            _ => return Err(Error::new(Errno::EFAULT)),
        };
        let page = self.vaddr.align_down(PAGE_SIZE);
        if !self.perms.contains(permission)
            || self
                .mappings
                .iter()
                .any(|mapping| mapping.base_vaddr() == page)
        {
            return Err(Error::new(Errno::EACCES));
        }
        Ok(page)
    }

    pub fn install_page(&mut self, page: Vaddr, frame: Frame<()>) -> Result<()> {
        let guard = disable_preempt();
        let mut cursor = self
            .process
            .memory_space()
            .vm_space()
            .cursor_mut(&guard, &(page..page + PAGE_SIZE))
            .map_err(|_| Error::new(Errno::EFAULT))?;
        cursor.map(
            frame.clone().into(),
            PageProperty::new_user(self.perms, CachePolicy::Writeback),
        );
        self.mappings
            .push_back(VmMapping::new(page, self.perms, frame));
        Ok(())
    }
}

pub trait PageFaultHandler: Send + Sync + Debug {
    fn handle_page_fault(&self, context: PageFaultContext<'_>) -> Result<()>;
}

#[derive(Debug)]
pub struct DefaultPageFaultHandler;

impl PageFaultHandler for DefaultPageFaultHandler {
    fn handle_page_fault(&self, _context: PageFaultContext<'_>) -> Result<()> {
        Err(Error::new(Errno::EFAULT))
    }
}

#[derive(Debug)]
pub struct AllocationPageFaultHandler;

impl PageFaultHandler for AllocationPageFaultHandler {
    fn handle_page_fault(&self, mut context: PageFaultContext<'_>) -> Result<()> {
        let page = context.missing_page()?;
        let frame = FrameAllocOptions::new()
            .zeroed(true)
            .alloc_frame()
            .map_err(|_| Error::new(Errno::ENOMEM))?;
        context.install_page(page, frame)
    }
}
