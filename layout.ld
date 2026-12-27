ENTRY(_start)
PHDRS {
 code PT_LOAD FILEHDR PHDRS FLAGS(5);
 data PT_LOAD FLAGS(6);
 stack PT_GNU_STACK FLAGS(6);
}
SECTIONS {
 . = 0x400000 + SIZEOF_HEADERS;
 .text : { *(.text .text.*) } :code
 .rodata : { *(.rodata .rodata.*) *(.got .got.*) *(.data.rel.ro*) } :code
 . = ALIGN(4096);
 .startup : { boot_begin = .; *(.startup) . = ALIGN(4096); boot_end = .; } :code
 .data : { *(.data .data.*) } :data
 .bss : { *(.bss.*STATE*) *(.bss.*SCREEN*) *(.bss .bss.*) *(COMMON) } :data
 /DISCARD/ : { *(.eh_frame*) *(.comment) *(.note*) }
}
