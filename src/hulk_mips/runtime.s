# The runtime of the MIPS backend, for SPIM.
#
# Words are 8 bytes, little-endian: low half at +0, high half (the tag) at +4.
#   Number   an f64 (canonical NaN 0x7FF80000_00000000)
#   Boolean  high 0xFFF90000, low 0 or 1
#   Pointer  high 0xFFFA0000, low the address
#   null     high 0xFFFB0000
#
# Heap objects start with the address of their type descriptor:
#   object  [descriptor | padding | attributes, 8 bytes each]
#   string  [descriptor | length | bytes... 0]
#   vector  [descriptor | length | capacity | cursor | items]
# Type descriptors: [name | kind | attribute count | conforms | type id | vtable...]
# with kind 0 object, 1 function, 2 string, 3 vector.
#
# Helpers (rt_*) take their arguments in $a0-$a3 and $f12/$f14 and return in
# $v0/$v1 or $f0. Natives called from HULK code (h_*) use the HULK convention:
# arguments on the stack, the word returned in $v0/$v1.
#
# Memory is managed by a mark-sweep garbage collector. The heap is an arena
# of blocks, each with an 8-byte header before the object: [size | flags],
# with the flags FREE, MARKED and RAW (a block without a type descriptor, like
# the elements of a vector). A bitmap records where blocks start.
#
# Allocating never collects: past a threshold it sets rt_gc_pending, and the
# collection happens at the next safepoint (the entry of a function or a
# label of the generated code), where every live value is in the stack. The
# roots are the 8-aligned words of the stack whose high half is the pointer
# tag and whose low half is the start of a block in use. So the stack must
# stay 8-aligned, and a runtime function that calls HULK code (toString)
# must keep, in an 8-aligned slot of its frame, a tagged copy of every
# pointer it needs afterwards.

        .data
        .align 3
rt_span_start:  .word 0
rt_span_end:    .word 0
rt_depth:       .word 0
rt_stack_base:  .word 0
rt_heap_start:  .word 0
rt_heap_top:    .word 0
rt_heap_end:    .word 0
rt_bitmap:      .word 0
rt_free_list:   .word 0
rt_allocated:   .word 0
rt_threshold:   .word 0
rt_min_threshold: .word 0
rt_gc_pending:  .word 0
rt_seed:        .word 2463534242
rt_numbuf:      .space 64
rt_tmpdigits:   .space 32

rt_marker:              .asciiz "@@HULK_ERROR@@ "
rt_start_marker:        .asciiz "@@HULK_START@@"
rt_msg_null:            .asciiz "Cannot use the value of a loop with no iterations"
rt_msg_expected_number: .asciiz "Expected Number, got "
rt_msg_expected_boolean: .asciiz "Expected Boolean, got "
rt_msg_stack:           .asciiz "Stack overflow"
rt_msg_method:          .asciiz "Method "
rt_msg_not_defined:     .asciiz " is not defined in "
rt_msg_cast:            .asciiz "Cannot cast "
rt_msg_to:              .asciiz " to "
rt_msg_index:           .asciiz "Index "
rt_msg_out_of_range:    .asciiz " out of range for vector of size "
rt_msg_integer:         .asciiz "Index must be an integer, got "
rt_msg_cannot_index:    .asciiz "Cannot index "
rt_msg_memory:          .asciiz "Out of memory"
rt_name_number:         .asciiz "Number"
rt_name_boolean:        .asciiz "Boolean"
rt_name_null:           .asciiz "Null"

        .align 3
rt_str_true:     .word ht_String, 4
                 .asciiz "true"
        .align 3
rt_str_false:    .word ht_String, 5
                 .asciiz "false"
        .align 3
rt_str_null:     .word ht_String, 4
                 .asciiz "null"
        .align 3
rt_str_function: .word ht_String, 10
                 .asciiz "<function>"
        .align 3
rt_str_open:     .word ht_String, 1
                 .asciiz "["
        .align 3
rt_str_close:    .word ht_String, 1
                 .asciiz "]"
        .align 3
rt_str_comma:    .word ht_String, 2
                 .asciiz ", "
        .align 3
rt_str_space:    .word ht_String, 1
                 .asciiz " "
        .align 3

        .text
        .globl main
main:
        # An 8-aligned stack, whose base ends the scan for roots.
        li $t0, -8
        and $sp, $sp, $t0
        sw $sp, rt_stack_base
        # The arena of the heap, and its bitmap of block starts (1 bit for
        # every 8 bytes). Fresh memory from sbrk is zero.
        lw $a0, rt_heap_size
        addiu $a0, $a0, 8
        li $v0, 9
        syscall
        addiu $v0, $v0, 7
        li $t0, -8
        and $v0, $v0, $t0
        sw $v0, rt_heap_start
        sw $v0, rt_heap_top
        lw $t1, rt_heap_size
        addu $t1, $v0, $t1
        sw $t1, rt_heap_end
        lw $a0, rt_heap_size
        srl $a0, $a0, 6
        addiu $a0, $a0, 8
        li $v0, 9
        syscall
        sw $v0, rt_bitmap
        # Collect after min(1 MB, heap / 4) bytes.
        lw $t0, rt_heap_size
        srl $t0, $t0, 2
        li $t1, 1048576
        ble $t0, $t1, main_threshold
        move $t0, $t1
main_threshold:
        sw $t0, rt_min_threshold
        sw $t0, rt_threshold
        # Where the output of the program starts: some versions of SPIM print
        # a banner before it, even with -quiet.
        li $v0, 4
        la $a0, rt_start_marker
        syscall
        jal h__Sentry
        li $v0, 10
        syscall

# ---------------------------------------------------------------- calls

# Counts the depth of HULK calls, which is limited to 10000.
rt_enter:
        lw $t0, rt_depth
        addiu $t0, $t0, 1
        sw $t0, rt_depth
        li $t1, 10000
        bgt $t0, $t1, rt_error_stack
        # A safepoint: the arguments are in the stack.
        lw $t0, rt_gc_pending
        beqz $t0, rt_enter_done
        addiu $sp, $sp, -8
        sw $ra, 0($sp)
        jal rt_collect
        lw $ra, 0($sp)
        addiu $sp, $sp, 8
rt_enter_done:
        jr $ra

# Keeps $v0/$v1, the value being returned.
rt_leave:
        lw $t0, rt_depth
        addiu $t0, $t0, -1
        sw $t0, rt_depth
        jr $ra

# ---------------------------------------------------------------- errors

# Prints the marker and the span of the error. The message follows, and
# rt_error_end finishes the program.
rt_error_begin:
        li $v0, 4
        la $a0, rt_marker
        syscall
        li $v0, 1
        lw $a0, rt_span_start
        syscall
        li $v0, 11
        li $a0, 32
        syscall
        li $v0, 1
        lw $a0, rt_span_end
        syscall
        li $v0, 11
        li $a0, 32
        syscall
        jr $ra

rt_error_end:
        li $v0, 11
        li $a0, 10
        syscall
        li $v0, 10
        syscall

# $a0: a C string.
rt_print_cstr:
        li $v0, 4
        syscall
        jr $ra

rt_error_null:
        jal rt_error_begin
        la $a0, rt_msg_null
        jal rt_print_cstr
        j rt_error_end

rt_error_stack:
        jal rt_error_begin
        la $a0, rt_msg_stack
        jal rt_print_cstr
        j rt_error_end

# $a0/$a1: the word, $a2: the message before its type name.
rt_error_expected:
        move $s0, $a0
        move $s1, $a1
        move $s2, $a2
        jal rt_error_begin
        move $a0, $s2
        jal rt_print_cstr
        move $a0, $s0
        move $a1, $s1
        jal rt_type_name
        move $a0, $v0
        jal rt_print_cstr
        j rt_error_end

# ---------------------------------------------------------------- values

# $a0/$a1: a word. Returns its type descriptor in $v0; null uses Object's.
rt_type_of:
        srl $t0, $a1, 16
        li $t1, 0xFFF9
        beq $t0, $t1, rt_type_of_boolean
        li $t1, 0xFFFA
        beq $t0, $t1, rt_type_of_pointer
        li $t1, 0xFFFB
        beq $t0, $t1, rt_type_of_null
        la $v0, ht_Number
        jr $ra
rt_type_of_boolean:
        la $v0, ht_Boolean
        jr $ra
rt_type_of_null:
        la $v0, ht_Object
        jr $ra
rt_type_of_pointer:
        lw $v0, 0($a0)
        jr $ra

# $a0/$a1: a word. Returns the name of its type in $v0, a C string.
rt_type_name:
        srl $t0, $a1, 16
        li $t1, 0xFFF9
        beq $t0, $t1, rt_type_name_boolean
        li $t1, 0xFFFA
        beq $t0, $t1, rt_type_name_pointer
        li $t1, 0xFFFB
        beq $t0, $t1, rt_type_name_null
        la $v0, rt_name_number
        jr $ra
rt_type_name_boolean:
        la $v0, rt_name_boolean
        jr $ra
rt_type_name_null:
        la $v0, rt_name_null
        jr $ra
rt_type_name_pointer:
        lw $t2, 0($a0)
        lw $v0, 0($t2)
        jr $ra

# $a1: the high half of a word. Returns 1 in $v0 if it is a Number.
rt_is_number:
        srl $t0, $a1, 16
        li $v0, 1
        li $t1, 0xFFF9
        blt $t0, $t1, rt_is_number_done
        li $t1, 0xFFFB
        bgt $t0, $t1, rt_is_number_done
        li $v0, 0
rt_is_number_done:
        jr $ra

# $a0/$a1: a word that must be a Number.
rt_check_number:
        srl $t0, $a1, 16
        li $t1, 0xFFF9
        blt $t0, $t1, rt_check_number_ok
        li $t1, 0xFFFB
        bgt $t0, $t1, rt_check_number_ok
        beq $t0, $t1, rt_error_null
        la $a2, rt_msg_expected_number
        j rt_error_expected
rt_check_number_ok:
        jr $ra

# $a0/$a1: a word that must be a Boolean.
rt_check_boolean:
        srl $t0, $a1, 16
        li $t1, 0xFFF9
        beq $t0, $t1, rt_check_boolean_ok
        li $t1, 0xFFFB
        beq $t0, $t1, rt_error_null
        la $a2, rt_msg_expected_boolean
        j rt_error_expected
rt_check_boolean_ok:
        jr $ra

# Makes the NaN in $f0 canonical, so it cannot be taken for a tag.
rt_normalize:
        c.eq.d $f0, $f0
        bc1t rt_normalize_done
        li $t0, 0
        li $t1, 0x7FF80000
        mtc1 $t0, $f0
        mtc1 $t1, $f1
rt_normalize_done:
        jr $ra

# $a0/$a1 and $a2/$a3: two words. Returns 1 in $v0 if they are the same:
# equal numbers or strings, or the same word.
rt_same:
        addiu $sp, $sp, -8
        sw $ra, 0($sp)
        jal rt_is_number
        move $t3, $v0
        move $t4, $a1
        move $a1, $a3
        jal rt_is_number
        move $a1, $t4
        and $t5, $t3, $v0
        beqz $t5, rt_same_not_numbers
        mtc1 $a0, $f12
        mtc1 $a1, $f13
        mtc1 $a2, $f14
        mtc1 $a3, $f15
        li $v0, 1
        c.eq.d $f12, $f14
        bc1t rt_same_done
        li $v0, 0
        j rt_same_done
rt_same_not_numbers:
        # Two strings are compared by content.
        srl $t0, $a1, 16
        srl $t1, $a3, 16
        li $t2, 0xFFFA
        bne $t0, $t2, rt_same_words
        bne $t1, $t2, rt_same_words
        lw $t0, 0($a0)
        lw $t1, 0($a2)
        la $t2, ht_String
        bne $t0, $t2, rt_same_words
        bne $t1, $t2, rt_same_words
        move $a1, $a2
        jal rt_string_equals
        j rt_same_done
rt_same_words:
        li $v0, 0
        bne $a0, $a2, rt_same_done
        bne $a1, $a3, rt_same_done
        li $v0, 1
rt_same_done:
        lw $ra, 0($sp)
        addiu $sp, $sp, 8
        jr $ra

# $a0, $a1: two strings. Returns 1 in $v0 if they have the same bytes.
rt_string_equals:
        lw $t0, 4($a0)
        lw $t1, 4($a1)
        li $v0, 0
        bne $t0, $t1, rt_string_equals_done
        addiu $t2, $a0, 8
        addiu $t3, $a1, 8
rt_string_equals_loop:
        beqz $t0, rt_string_equals_yes
        lbu $t4, 0($t2)
        lbu $t5, 0($t3)
        bne $t4, $t5, rt_string_equals_done
        addiu $t2, $t2, 1
        addiu $t3, $t3, 1
        addiu $t0, $t0, -1
        j rt_string_equals_loop
rt_string_equals_yes:
        li $v0, 1
rt_string_equals_done:
        jr $ra

# $a0/$a1: a word, $a2: a type id. Returns 1 in $v0 if the word conforms to
# the type. null conforms to nothing.
rt_conforms:
        addiu $sp, $sp, -8
        sw $ra, 0($sp)
        srl $t0, $a1, 16
        li $t1, 0xFFFB
        li $v0, 0
        beq $t0, $t1, rt_conforms_done
        li $v0, 1
        la $t2, ht_Object
        lw $t2, 16($t2)
        beq $a2, $t2, rt_conforms_done
        jal rt_type_of
        lw $t2, 16($v0)
        move $t3, $v0
        li $v0, 1
        beq $a2, $t2, rt_conforms_done
        lw $t3, 12($t3)
rt_conforms_loop:
        lw $t2, 0($t3)
        li $v0, 0
        li $t4, -1
        beq $t2, $t4, rt_conforms_done
        li $v0, 1
        beq $t2, $a2, rt_conforms_done
        addiu $t3, $t3, 4
        j rt_conforms_loop
rt_conforms_done:
        lw $ra, 0($sp)
        addiu $sp, $sp, 8
        jr $ra

# $a0/$a1: a word, $a2: a type id, $a3: its name. Fails unless the word
# conforms to the type.
rt_cast:
        addiu $sp, $sp, -24
        sw $ra, 0($sp)
        sw $a0, 4($sp)
        sw $a1, 8($sp)
        sw $a3, 12($sp)
        jal rt_conforms
        lw $ra, 0($sp)
        bnez $v0, rt_cast_done
        jal rt_error_begin
        la $a0, rt_msg_cast
        jal rt_print_cstr
        lw $a0, 4($sp)
        lw $a1, 8($sp)
        jal rt_type_name
        move $a0, $v0
        jal rt_print_cstr
        la $a0, rt_msg_to
        jal rt_print_cstr
        lw $a0, 12($sp)
        jal rt_print_cstr
        j rt_error_end
rt_cast_done:
        addiu $sp, $sp, 24
        jr $ra

# $a0/$a1: the receiver, $a2: a method id. Returns in $v0 the address of the
# method in the dynamic type of the receiver. null only has the methods of
# Object, whose ids are 0 to 2.
rt_dispatch:
        addiu $sp, $sp, -16
        sw $ra, 0($sp)
        sw $a0, 4($sp)
        sw $a1, 8($sp)
        sw $a2, 12($sp)
        srl $t0, $a1, 16
        li $t1, 0xFFFB
        bne $t0, $t1, rt_dispatch_lookup
        li $t1, 2
        bgt $a2, $t1, rt_error_null
rt_dispatch_lookup:
        jal rt_type_of
        lw $t0, 12($sp)
        sll $t0, $t0, 2
        addu $t0, $t0, $v0
        lw $v0, 20($t0)
        beqz $v0, rt_dispatch_missing
        lw $ra, 0($sp)
        addiu $sp, $sp, 16
        jr $ra
rt_dispatch_missing:
        jal rt_error_begin
        la $a0, rt_msg_method
        jal rt_print_cstr
        lw $t0, 12($sp)
        sll $t0, $t0, 2
        la $t1, rt_method_names
        addu $t0, $t0, $t1
        lw $a0, 0($t0)
        jal rt_print_cstr
        la $a0, rt_msg_not_defined
        jal rt_print_cstr
        lw $a0, 4($sp)
        lw $a1, 8($sp)
        jal rt_type_name
        move $a0, $v0
        jal rt_print_cstr
        j rt_error_end

# ---------------------------------------------------------------- memory

# Block flags.
#   1 FREE, 2 MARKED, 4 RAW

# $a0: a size in bytes. Returns in $v0 an object of that size, 8-aligned.
rt_alloc:
        li $a1, 0
        j rt_alloc_block

# $a0: a size in bytes. Returns raw memory, which the collector does not take
# for an object: it is only reached through the object that owns it.
rt_alloc_raw:
        li $a1, 4

# $a0: the size, $a1: the flags of the block. Takes the first free block that
# fits, splitting it if 16 bytes or more are left, or else the top of the heap.
rt_alloc_block:
        addiu $a0, $a0, 15
        li $t0, -8
        and $a0, $a0, $t0
        # Count it, and ask for a collection past the threshold.
        lw $t0, rt_allocated
        addu $t0, $t0, $a0
        sw $t0, rt_allocated
        lw $t1, rt_threshold
        lw $t2, rt_gc_stress
        or $t2, $t2, $zero
        bnez $t2, rt_alloc_pending
        blt $t0, $t1, rt_alloc_search
rt_alloc_pending:
        li $t0, 1
        sw $t0, rt_gc_pending
rt_alloc_search:
        # $t3: where the link to the current block is; $t4: the block.
        la $t3, rt_free_list
        lw $t4, 0($t3)
rt_alloc_next:
        beqz $t4, rt_alloc_top
        lw $t5, 0($t4)
        bge $t5, $a0, rt_alloc_found
        addiu $t3, $t4, 8
        lw $t4, 8($t4)
        j rt_alloc_next
rt_alloc_found:
        lw $t6, 8($t4)
        subu $t7, $t5, $a0
        li $t0, 16
        blt $t7, $t0, rt_alloc_whole
        # Split: the rest is a new free block in the place of this one.
        addu $t0, $t4, $a0
        sw $t7, 0($t0)
        li $t1, 1
        sw $t1, 4($t0)
        sw $t6, 8($t0)
        sw $t0, 0($t3)
        move $t5, $a0
        move $a2, $t0
        move $t8, $ra
        jal rt_bitmap_set
        move $ra, $t8
        j rt_alloc_use
rt_alloc_whole:
        sw $t6, 0($t3)
rt_alloc_use:
        sw $t5, 0($t4)
        sw $a1, 4($t4)
        addiu $v0, $t4, 8
        jr $ra
rt_alloc_top:
        lw $t4, rt_heap_top
        addu $t0, $t4, $a0
        lw $t1, rt_heap_end
        bgt $t0, $t1, rt_error_memory
        sw $t0, rt_heap_top
        sw $a0, 0($t4)
        sw $a1, 4($t4)
        move $a2, $t4
        move $t8, $ra
        jal rt_bitmap_set
        move $ra, $t8
        addiu $v0, $t4, 8
        jr $ra

# $a2: a block. Records that a block starts there. Uses $t0-$t2, $t9.
rt_bitmap_set:
        lw $t0, rt_heap_start
        subu $t0, $a2, $t0
        srl $t0, $t0, 3
        srl $t1, $t0, 3
        lw $t9, rt_bitmap
        addu $t1, $t1, $t9
        andi $t0, $t0, 7
        li $t2, 1
        sllv $t2, $t2, $t0
        lbu $t0, 0($t1)
        or $t0, $t0, $t2
        sb $t0, 0($t1)
        jr $ra

# $a2: a block. Forgets that a block starts there.
rt_bitmap_clear:
        lw $t0, rt_heap_start
        subu $t0, $a2, $t0
        srl $t0, $t0, 3
        srl $t1, $t0, 3
        lw $t9, rt_bitmap
        addu $t1, $t1, $t9
        andi $t0, $t0, 7
        li $t2, 1
        sllv $t2, $t2, $t0
        nor $t2, $t2, $zero
        lbu $t0, 0($t1)
        and $t0, $t0, $t2
        sb $t0, 0($t1)
        jr $ra

# $a0: an address. Returns in $v0 the block of the object it points to, or 0
# if it is not an object in use: outside the heap, not the start of a block,
# free or raw.
rt_object_block:
        li $v0, 0
        lw $t0, rt_heap_start
        addiu $t0, $t0, 8
        blt $a0, $t0, rt_object_block_done
        lw $t0, rt_heap_top
        bge $a0, $t0, rt_object_block_done
        andi $t0, $a0, 7
        bnez $t0, rt_object_block_done
        addiu $t3, $a0, -8
        lw $t0, rt_heap_start
        subu $t0, $t3, $t0
        srl $t0, $t0, 3
        srl $t1, $t0, 3
        lw $t9, rt_bitmap
        addu $t1, $t1, $t9
        lbu $t1, 0($t1)
        andi $t0, $t0, 7
        srlv $t1, $t1, $t0
        andi $t1, $t1, 1
        beqz $t1, rt_object_block_done
        lw $t0, 4($t3)
        andi $t0, $t0, 5
        bnez $t0, rt_object_block_done
        move $v0, $t3
rt_object_block_done:
        jr $ra

rt_error_memory:
        jal rt_error_begin
        la $a0, rt_msg_memory
        jal rt_print_cstr
        j rt_error_end

# ---------------------------------------------------------------- collector

# Mark and sweep. Called at safepoints only; keeps $fp and $sp.
rt_collect:
        # The registers saved here may hold raw pointers of the callers: the
        # slot next to them is cleared so they never look like a root.
        addiu $sp, $sp, -16
        sw $ra, 0($sp)
        sw $s0, 4($sp)
        sw $s1, 8($sp)
        sw $zero, 12($sp)
        # The roots: every 8-aligned word of the stack.
        move $s0, $sp
        lw $s1, rt_stack_base
rt_collect_roots:
        bge $s0, $s1, rt_collect_sweep
        lw $a0, 0($s0)
        lw $t0, 4($s0)
        li $t1, 0xFFFA0000
        bne $t0, $t1, rt_collect_next_root
        jal rt_mark
rt_collect_next_root:
        addiu $s0, $s0, 8
        j rt_collect_roots
rt_collect_sweep:
        jal rt_sweep
        sw $zero, rt_allocated
        sw $zero, rt_gc_pending
        lw $ra, 0($sp)
        lw $s0, 4($sp)
        lw $s1, 8($sp)
        addiu $sp, $sp, 16
        jr $ra

# $a0: an address. Marks the object there, if it is one, and everything it
# reaches, with a work list in the stack below $sp.
rt_mark:
        addiu $sp, $sp, -16
        sw $ra, 0($sp)
        sw $s2, 4($sp)
        sw $s3, 8($sp)
        move $s2, $sp
        addiu $sp, $sp, -8
        sw $a0, 0($sp)
rt_mark_loop:
        beq $sp, $s2, rt_mark_done
        lw $a0, 0($sp)
        addiu $sp, $sp, 8
        jal rt_object_block
        beqz $v0, rt_mark_loop
        lw $t0, 4($v0)
        andi $t1, $t0, 2
        bnez $t1, rt_mark_loop
        ori $t0, $t0, 2
        sw $t0, 4($v0)
        # The children, by the kind of the type: objects and functions have
        # attributes, vectors their elements, strings nothing.
        addiu $s3, $v0, 8
        lw $t0, 0($s3)
        lw $t1, 4($t0)
        li $t2, 2
        beq $t1, $t2, rt_mark_loop
        li $t2, 3
        beq $t1, $t2, rt_mark_vector
        lw $t2, 8($t0)
        addiu $t3, $s3, 8
        j rt_mark_words
rt_mark_vector:
        # The block of the elements is marked here: nothing else reaches it.
        lw $t3, 16($s3)
        lw $t0, -4($t3)
        ori $t0, $t0, 2
        sw $t0, -4($t3)
        lw $t2, 4($s3)
rt_mark_words:
        # $t3: the first of $t2 words; push the ones that are pointers.
        beqz $t2, rt_mark_loop
        lw $t4, 4($t3)
        li $t5, 0xFFFA0000
        bne $t4, $t5, rt_mark_skip
        lw $t4, 0($t3)
        addiu $sp, $sp, -8
        sw $t4, 0($sp)
rt_mark_skip:
        addiu $t3, $t3, 8
        addiu $t2, $t2, -1
        j rt_mark_words
rt_mark_done:
        lw $ra, 0($sp)
        lw $s2, 4($sp)
        lw $s3, 8($sp)
        addiu $sp, $sp, 16
        jr $ra

# Frees the blocks that are not marked, joins the free blocks that are next
# to each other and rebuilds the free list. The next collection comes after
# allocating as much as is still in use (at least the minimum), but no more
# than half of the free space, so it comes before the heap runs out.
rt_sweep:
        addiu $sp, $sp, -24
        sw $ra, 0($sp)
        sw $s0, 4($sp)
        sw $s1, 8($sp)
        sw $s2, 12($sp)
        sw $s3, 16($sp)
        lw $s0, rt_heap_start
        lw $s1, rt_heap_top
        # $s2: the free block being extended, $s3: the bytes in use.
        li $s2, 0
        li $s3, 0
        sw $zero, rt_free_list
rt_sweep_loop:
        bge $s0, $s1, rt_sweep_done
        lw $t0, 0($s0)
        lw $t1, 4($s0)
        andi $t2, $t1, 1
        bnez $t2, rt_sweep_free
        andi $t2, $t1, 2
        beqz $t2, rt_sweep_free
        # In use: clear the mark.
        andi $t1, $t1, 0xFFFD
        sw $t1, 4($s0)
        addu $s3, $s3, $t0
        li $s2, 0
        addu $s0, $s0, $t0
        j rt_sweep_loop
rt_sweep_free:
        # In stress mode the freed memory is poisoned, so a pointer the
        # collector missed reads garbage instead of the old contents.
        lw $t2, rt_gc_stress
        beqz $t2, rt_sweep_join
        addiu $t2, $s0, 8
        addu $t3, $s0, $t0
        li $t4, 0xDEADBEEF
rt_sweep_poison:
        bge $t2, $t3, rt_sweep_join
        sw $t4, 0($t2)
        addiu $t2, $t2, 4
        j rt_sweep_poison
rt_sweep_join:
        beqz $s2, rt_sweep_new_free
        # Join it to the free block before it.
        lw $t2, 0($s2)
        addu $t2, $t2, $t0
        sw $t2, 0($s2)
        move $a2, $s0
        addu $s0, $s0, $t0
        jal rt_bitmap_clear
        j rt_sweep_loop
rt_sweep_new_free:
        li $t1, 1
        sw $t1, 4($s0)
        lw $t2, rt_free_list
        sw $t2, 8($s0)
        sw $s0, rt_free_list
        move $s2, $s0
        addu $s0, $s0, $t0
        j rt_sweep_loop
rt_sweep_done:
        lw $t0, rt_min_threshold
        bge $s3, $t0, rt_sweep_cap
        move $t0, $s3
        lw $t0, rt_min_threshold
        j rt_sweep_threshold
rt_sweep_cap:
        move $t0, $s3
rt_sweep_threshold:
        # At most half of the free space.
        lw $t1, rt_heap_size
        subu $t1, $t1, $s3
        srl $t1, $t1, 1
        ble $t0, $t1, rt_sweep_store
        move $t0, $t1
rt_sweep_store:
        sw $t0, rt_threshold
        lw $ra, 0($sp)
        lw $s0, 4($sp)
        lw $s1, 8($sp)
        lw $s2, 12($sp)
        lw $s3, 16($sp)
        addiu $sp, $sp, 24
        jr $ra

# $a0: a type descriptor. Returns a new object with null attributes.
rt_new_object:
        addiu $sp, $sp, -8
        sw $ra, 0($sp)
        sw $s0, 4($sp)
        move $s0, $a0
        lw $t0, 8($s0)
        sll $t0, $t0, 3
        addiu $a0, $t0, 8
        jal rt_alloc
        sw $s0, 0($v0)
        lw $t0, 8($s0)
        addiu $t1, $v0, 8
        li $t2, 0xFFFB0000
rt_new_object_loop:
        beqz $t0, rt_new_object_done
        sw $zero, 0($t1)
        sw $t2, 4($t1)
        addiu $t1, $t1, 8
        addiu $t0, $t0, -1
        j rt_new_object_loop
rt_new_object_done:
        lw $ra, 0($sp)
        lw $s0, 4($sp)
        addiu $sp, $sp, 8
        jr $ra

# $a0: a vector type descriptor, $a1: its length. Returns a new vector of null.
rt_new_vector:
        addiu $sp, $sp, -16
        sw $ra, 0($sp)
        sw $s0, 4($sp)
        sw $s1, 8($sp)
        sw $s2, 12($sp)
        move $s0, $a0
        move $s1, $a1
        li $a0, 24
        jal rt_alloc
        move $s2, $v0
        sw $s0, 0($s2)
        sw $s1, 4($s2)
        move $t0, $s1
        li $t1, 4
        bge $t0, $t1, rt_new_vector_capacity
        move $t0, $t1
rt_new_vector_capacity:
        sw $t0, 8($s2)
        li $t1, -1
        sw $t1, 12($s2)
        sll $a0, $t0, 3
        jal rt_alloc_raw
        sw $v0, 16($s2)
        move $t0, $s1
        move $t1, $v0
        li $t2, 0xFFFB0000
rt_new_vector_loop:
        beqz $t0, rt_new_vector_done
        sw $zero, 0($t1)
        sw $t2, 4($t1)
        addiu $t1, $t1, 8
        addiu $t0, $t0, -1
        j rt_new_vector_loop
rt_new_vector_done:
        move $v0, $s2
        lw $ra, 0($sp)
        lw $s0, 4($sp)
        lw $s1, 8($sp)
        lw $s2, 12($sp)
        addiu $sp, $sp, 16
        jr $ra

# $a0/$a1: a vector, $a2/$a3: an index. Returns in $v0 the address of the
# element, or fails like the other backends.
rt_index:
        addiu $sp, $sp, -24
        sw $ra, 0($sp)
        sw $a0, 4($sp)
        sw $a1, 8($sp)
        sw $a2, 12($sp)
        sw $a3, 16($sp)
        srl $t0, $a1, 16
        li $t1, 0xFFFA
        bne $t0, $t1, rt_index_not_vector
        lw $t2, 0($a0)
        lw $t3, 4($t2)
        li $t1, 3
        bne $t3, $t1, rt_index_not_vector
        move $a0, $a2
        move $a1, $a3
        jal rt_check_number
        lw $t0, 12($sp)
        lw $t1, 16($sp)
        mtc1 $t0, $f12
        mtc1 $t1, $f13
        jal rt_is_integer
        beqz $v0, rt_index_not_integer
        lw $t0, 4($sp)
        lw $t1, 4($t0)
        mtc1 $t1, $f2
        cvt.d.w $f2, $f2
        li.d $f4, 0.0
        c.lt.d $f12, $f4
        bc1t rt_index_out_of_range
        c.le.d $f2, $f12
        bc1t rt_index_out_of_range
        trunc.w.d $f6, $f12
        mfc1 $t2, $f6
        sll $t2, $t2, 3
        lw $t3, 16($t0)
        addu $v0, $t3, $t2
        lw $ra, 0($sp)
        addiu $sp, $sp, 24
        jr $ra
rt_index_not_vector:
        lw $a0, 4($sp)
        lw $a1, 8($sp)
        srl $t0, $a1, 16
        li $t1, 0xFFFB
        beq $t0, $t1, rt_error_null
        move $s0, $a0
        move $s1, $a1
        jal rt_error_begin
        la $a0, rt_msg_cannot_index
        jal rt_print_cstr
        move $a0, $s0
        move $a1, $s1
        jal rt_type_name
        move $a0, $v0
        jal rt_print_cstr
        j rt_error_end
rt_index_not_integer:
        mov.d $f20, $f12
        jal rt_error_begin
        la $a0, rt_msg_integer
        jal rt_print_cstr
        mov.d $f12, $f20
        jal rt_print_number
        j rt_error_end
rt_index_out_of_range:
        mov.d $f20, $f12
        jal rt_error_begin
        la $a0, rt_msg_index
        jal rt_print_cstr
        mov.d $f12, $f20
        jal rt_print_number
        la $a0, rt_msg_out_of_range
        jal rt_print_cstr
        lw $t0, 4($sp)
        lw $a0, 4($t0)
        li $v0, 1
        syscall
        j rt_error_end

# ---------------------------------------------------------------- strings

# $a0: a C string. Returns a new string with its bytes.
rt_string_from_cstr:
        addiu $sp, $sp, -16
        sw $ra, 0($sp)
        sw $s0, 4($sp)
        sw $s1, 8($sp)
        move $s0, $a0
        li $s1, 0
rt_string_from_cstr_length:
        addu $t0, $s0, $s1
        lbu $t1, 0($t0)
        beqz $t1, rt_string_from_cstr_alloc
        addiu $s1, $s1, 1
        j rt_string_from_cstr_length
rt_string_from_cstr_alloc:
        addiu $a0, $s1, 9
        jal rt_alloc
        la $t0, ht_String
        sw $t0, 0($v0)
        sw $s1, 4($v0)
        move $t0, $s0
        addiu $t1, $v0, 8
rt_string_from_cstr_copy:
        lbu $t2, 0($t0)
        sb $t2, 0($t1)
        beqz $t2, rt_string_from_cstr_done
        addiu $t0, $t0, 1
        addiu $t1, $t1, 1
        j rt_string_from_cstr_copy
rt_string_from_cstr_done:
        lw $ra, 0($sp)
        lw $s0, 4($sp)
        lw $s1, 8($sp)
        addiu $sp, $sp, 16
        jr $ra

# $a0, $a1: two strings. Returns a new string with both.
rt_concat:
        addiu $sp, $sp, -16
        sw $ra, 0($sp)
        sw $s0, 4($sp)
        sw $s1, 8($sp)
        sw $s2, 12($sp)
        move $s0, $a0
        move $s1, $a1
        lw $t0, 4($s0)
        lw $t1, 4($s1)
        addu $s2, $t0, $t1
        addiu $a0, $s2, 9
        jal rt_alloc
        la $t0, ht_String
        sw $t0, 0($v0)
        sw $s2, 4($v0)
        addiu $t1, $v0, 8
        lw $t2, 4($s0)
        addiu $t3, $s0, 8
rt_concat_first:
        beqz $t2, rt_concat_second_start
        lbu $t4, 0($t3)
        sb $t4, 0($t1)
        addiu $t1, $t1, 1
        addiu $t3, $t3, 1
        addiu $t2, $t2, -1
        j rt_concat_first
rt_concat_second_start:
        lw $t2, 4($s1)
        addiu $t3, $s1, 8
rt_concat_second:
        beqz $t2, rt_concat_done
        lbu $t4, 0($t3)
        sb $t4, 0($t1)
        addiu $t1, $t1, 1
        addiu $t3, $t3, 1
        addiu $t2, $t2, -1
        j rt_concat_second
rt_concat_done:
        sb $zero, 0($t1)
        lw $ra, 0($sp)
        lw $s0, 4($sp)
        lw $s1, 8($sp)
        lw $s2, 12($sp)
        addiu $sp, $sp, 16
        jr $ra

# $a0/$a1: a word. Returns its text, a string, in $v0. Objects are asked for
# their toString().
rt_to_string:
        addiu $sp, $sp, -16
        sw $ra, 0($sp)
        sw $a0, 4($sp)
        sw $a1, 8($sp)
        srl $t0, $a1, 16
        li $t1, 0xFFF9
        beq $t0, $t1, rt_to_string_boolean
        li $t1, 0xFFFA
        beq $t0, $t1, rt_to_string_pointer
        li $t1, 0xFFFB
        beq $t0, $t1, rt_to_string_null
        mtc1 $a0, $f12
        mtc1 $a1, $f13
        jal rt_number_to_string
        j rt_to_string_done
rt_to_string_boolean:
        la $v0, rt_str_false
        beqz $a0, rt_to_string_done
        la $v0, rt_str_true
        j rt_to_string_done
rt_to_string_null:
        la $v0, rt_str_null
        j rt_to_string_done
rt_to_string_pointer:
        lw $t2, 0($a0)
        lw $t3, 4($t2)
        move $v0, $a0
        li $t1, 2
        beq $t3, $t1, rt_to_string_done
        li $t1, 3
        beq $t3, $t1, rt_to_string_vector
        # An object: call its toString() (method id 0).
        li $a2, 0
        jal rt_dispatch
        lw $a0, 4($sp)
        lw $a1, 8($sp)
        addiu $sp, $sp, -8
        sw $a0, 0($sp)
        sw $a1, 4($sp)
        jalr $v0
        addiu $sp, $sp, 8
        move $a0, $v0
        move $a1, $v1
        jal rt_to_string
        j rt_to_string_done
rt_to_string_vector:
        jal rt_vector_to_string
rt_to_string_done:
        lw $ra, 0($sp)
        addiu $sp, $sp, 16
        jr $ra

# $a0: a vector. Returns "[a, b, ...]" with the text of its elements.
# The vector and the text so far are kept as tagged roots at 16 and 24, since
# the toString() of the elements may collect.
rt_vector_to_string:
        addiu $sp, $sp, -32
        sw $ra, 0($sp)
        sw $s0, 4($sp)
        sw $s1, 8($sp)
        sw $s2, 12($sp)
        li $t0, 0xFFFA0000
        sw $a0, 16($sp)
        sw $t0, 20($sp)
        sw $zero, 24($sp)
        sw $zero, 28($sp)
        move $s0, $a0
        la $s1, rt_str_open
        li $s2, 0
rt_vector_to_string_loop:
        lw $t0, 4($s0)
        bge $s2, $t0, rt_vector_to_string_close
        beqz $s2, rt_vector_to_string_item
        move $a0, $s1
        la $a1, rt_str_comma
        jal rt_concat
        move $s1, $v0
        li $t0, 0xFFFA0000
        sw $s1, 24($sp)
        sw $t0, 28($sp)
rt_vector_to_string_item:
        lw $t0, 16($s0)
        sll $t1, $s2, 3
        addu $t0, $t0, $t1
        lw $a0, 0($t0)
        lw $a1, 4($t0)
        jal rt_to_string
        move $a0, $s1
        move $a1, $v0
        jal rt_concat
        move $s1, $v0
        li $t0, 0xFFFA0000
        sw $s1, 24($sp)
        sw $t0, 28($sp)
        addiu $s2, $s2, 1
        j rt_vector_to_string_loop
rt_vector_to_string_close:
        move $a0, $s1
        la $a1, rt_str_close
        jal rt_concat
        lw $ra, 0($sp)
        lw $s0, 4($sp)
        lw $s1, 8($sp)
        lw $s2, 12($sp)
        addiu $sp, $sp, 32
        jr $ra

# $a0/$a1: a word. Prints its text and a newline.
rt_print:
        addiu $sp, $sp, -8
        sw $ra, 0($sp)
        jal rt_to_string
        addiu $a0, $v0, 8
        li $v0, 4
        syscall
        li $v0, 11
        li $a0, 10
        syscall
        lw $ra, 0($sp)
        addiu $sp, $sp, 8
        jr $ra

# $f12: a number. Prints its text.
rt_print_number:
        addiu $sp, $sp, -8
        sw $ra, 0($sp)
        jal rt_number_to_string
        addiu $a0, $v0, 8
        li $v0, 4
        syscall
        lw $ra, 0($sp)
        addiu $sp, $sp, 8
        jr $ra

# ---------------------------------------------------------------- numbers

# $f12: x, |x| < 2^52 or not. Returns floor(x) in $f0. Uses $f2-$f6.
rt_floor:
        li.d $f2, 4503599627370496.0
        abs.d $f4, $f12
        c.lt.d $f4, $f2
        bc1t rt_floor_small
        mov.d $f0, $f12
        jr $ra
rt_floor_small:
        li.d $f4, 0.0
        c.lt.d $f12, $f4
        bc1t rt_floor_negative
        add.d $f0, $f12, $f2
        sub.d $f0, $f0, $f2
        j rt_floor_adjust
rt_floor_negative:
        sub.d $f0, $f12, $f2
        add.d $f0, $f0, $f2
rt_floor_adjust:
        # Rounding to nearest may have gone up.
        c.lt.d $f12, $f0
        bc1f rt_floor_done
        li.d $f6, 1.0
        sub.d $f0, $f0, $f6
rt_floor_done:
        jr $ra

# $f12: x. Returns x rounded towards zero in $f0.
rt_trunc:
        addiu $sp, $sp, -8
        sw $ra, 0($sp)
        li.d $f8, 0.0
        c.lt.d $f12, $f8
        bc1t rt_trunc_negative
        jal rt_floor
        j rt_trunc_done
rt_trunc_negative:
        neg.d $f12, $f12
        jal rt_floor
        neg.d $f0, $f0
        neg.d $f12, $f12
rt_trunc_done:
        lw $ra, 0($sp)
        addiu $sp, $sp, 8
        jr $ra

# $f12: x. Returns 1 in $v0 if x is an integer (not NaN or infinite).
rt_is_integer:
        addiu $sp, $sp, -8
        sw $ra, 0($sp)
        li $v0, 0
        # x - x is NaN when x is NaN or infinite.
        sub.d $f10, $f12, $f12
        c.eq.d $f10, $f10
        bc1f rt_is_integer_done
        jal rt_floor
        li $v0, 1
        c.eq.d $f0, $f12
        bc1t rt_is_integer_done
        li $v0, 0
rt_is_integer_done:
        lw $ra, 0($sp)
        addiu $sp, $sp, 8
        jr $ra

# $f12: x >= 0, an integer below 1e15. $a0: where to write its digits.
# Returns in $v0 the position after the last digit.
rt_write_integer:
        addiu $sp, $sp, -24
        sw $ra, 0($sp)
        sw $s0, 4($sp)
        sw $s1, 8($sp)
        s.d $f20, 16($sp)
        move $s0, $a0
        la $s1, rt_tmpdigits
        mov.d $f20, $f12
rt_write_integer_loop:
        # q = floor(x / 10), digit = x - 10 q
        li.d $f10, 10.0
        div.d $f12, $f20, $f10
        jal rt_floor
        li.d $f10, 10.0
        mul.d $f8, $f0, $f10
        sub.d $f8, $f20, $f8
        trunc.w.d $f8, $f8
        mfc1 $t0, $f8
        addiu $t0, $t0, 48
        sb $t0, 0($s1)
        addiu $s1, $s1, 1
        mov.d $f20, $f0
        li.d $f10, 0.0
        c.eq.d $f20, $f10
        bc1f rt_write_integer_loop
        # The digits are in reverse order.
        la $t1, rt_tmpdigits
rt_write_integer_reverse:
        addiu $s1, $s1, -1
        lbu $t0, 0($s1)
        sb $t0, 0($s0)
        addiu $s0, $s0, 1
        bne $s1, $t1, rt_write_integer_reverse
        move $v0, $s0
        lw $ra, 0($sp)
        lw $s0, 4($sp)
        lw $s1, 8($sp)
        l.d $f20, 16($sp)
        addiu $sp, $sp, 24
        jr $ra

# $f12: a number. Returns its text, a string, in $v0. Integers below 1e15
# without decimals; others with up to 15 significant digits, in scientific
# notation outside [1e-5, 1e15).
rt_number_to_string:
        addiu $sp, $sp, -48
        sw $ra, 0($sp)
        sw $s0, 4($sp)
        sw $s1, 8($sp)
        sw $s2, 12($sp)
        sw $s3, 16($sp)
        s.d $f20, 24($sp)
        s.d $f22, 32($sp)
        la $s0, rt_numbuf
        mov.d $f20, $f12
        # NaN and infinities
        c.eq.d $f20, $f20
        bc1t rt_number_not_nan
        li $t0, 78
        sb $t0, 0($s0)
        li $t0, 97
        sb $t0, 1($s0)
        li $t0, 78
        sb $t0, 2($s0)
        addiu $s0, $s0, 3
        j rt_number_finish
rt_number_not_nan:
        li.d $f8, 0.0
        c.lt.d $f20, $f8
        bc1f rt_number_positive
        li $t0, 45
        sb $t0, 0($s0)
        addiu $s0, $s0, 1
        neg.d $f20, $f20
rt_number_positive:
        # x - x is NaN only when x is infinite.
        sub.d $f8, $f20, $f20
        c.eq.d $f8, $f8
        bc1t rt_number_finite
        li $t0, 105
        sb $t0, 0($s0)
        li $t0, 110
        sb $t0, 1($s0)
        li $t0, 102
        sb $t0, 2($s0)
        addiu $s0, $s0, 3
        j rt_number_finish
rt_number_finite:
        # Integers below 1e15
        li.d $f8, 1.0e15
        c.lt.d $f20, $f8
        bc1f rt_number_general
        mov.d $f12, $f20
        jal rt_floor
        c.eq.d $f0, $f20
        bc1f rt_number_general
        mov.d $f12, $f20
        move $a0, $s0
        jal rt_write_integer
        move $s0, $v0
        j rt_number_finish
rt_number_general:
        # y in [1, 10) and x = y 10^e, with e in $s1
        li $s1, 0
        mov.d $f22, $f20
        li.d $f10, 10.0
        li.d $f8, 1.0
rt_number_shrink:
        c.le.d $f10, $f22
        bc1f rt_number_grow
        div.d $f22, $f22, $f10
        addiu $s1, $s1, 1
        j rt_number_shrink
rt_number_grow:
        c.lt.d $f22, $f8
        bc1f rt_number_mantissa
        mul.d $f22, $f22, $f10
        addiu $s1, $s1, -1
        j rt_number_grow
rt_number_mantissa:
        # m = round(y 1e14), 15 digits; rounding may give 1e15
        li.d $f8, 1.0e14
        mul.d $f12, $f22, $f8
        li.d $f8, 0.5
        add.d $f12, $f12, $f8
        jal rt_floor
        mov.d $f22, $f0
        li.d $f8, 1.0e15
        c.le.d $f8, $f22
        bc1f rt_number_digits
        li.d $f10, 10.0
        div.d $f12, $f22, $f10
        li.d $f8, 0.5
        add.d $f12, $f12, $f8
        jal rt_floor
        mov.d $f22, $f0
        addiu $s1, $s1, 1
rt_number_digits:
        # The 15 digits go to the end of the buffer; $s2 is how many matter.
        mov.d $f12, $f22
        la $a0, rt_numbuf
        addiu $a0, $a0, 40
        jal rt_write_integer
        li $s2, 15
rt_number_trim:
        la $t0, rt_numbuf
        addiu $t0, $t0, 40
        addu $t0, $t0, $s2
        lbu $t1, -1($t0)
        li $t2, 48
        bne $t1, $t2, rt_number_layout
        li $t2, 1
        beq $s2, $t2, rt_number_layout
        addiu $s2, $s2, -1
        j rt_number_trim
rt_number_layout:
        la $s3, rt_numbuf
        addiu $s3, $s3, 40
        li $t0, -5
        blt $s1, $t0, rt_number_scientific
        li $t0, 15
        bge $s1, $t0, rt_number_scientific
        bltz $s1, rt_number_small
        # e >= 0: the point goes after e + 1 digits
        addiu $t3, $s1, 1
        li $t4, 0
rt_number_fixed_loop:
        beq $t4, $t3, rt_number_fixed_point
        li $t5, 48
        bge $t4, $s2, rt_number_fixed_put
        addu $t6, $s3, $t4
        lbu $t5, 0($t6)
rt_number_fixed_put:
        sb $t5, 0($s0)
        addiu $s0, $s0, 1
        addiu $t4, $t4, 1
        j rt_number_fixed_loop
rt_number_fixed_point:
        bge $t4, $s2, rt_number_finish
        li $t5, 46
        sb $t5, 0($s0)
        addiu $s0, $s0, 1
rt_number_fixed_fraction:
        bge $t4, $s2, rt_number_finish
        addu $t6, $s3, $t4
        lbu $t5, 0($t6)
        sb $t5, 0($s0)
        addiu $s0, $s0, 1
        addiu $t4, $t4, 1
        j rt_number_fixed_fraction
rt_number_small:
        # e < 0: "0." then -e - 1 zeros and the digits
        li $t5, 48
        sb $t5, 0($s0)
        li $t5, 46
        sb $t5, 1($s0)
        addiu $s0, $s0, 2
        sub $t3, $zero, $s1
        addiu $t3, $t3, -1
rt_number_small_zeros:
        beqz $t3, rt_number_small_digits
        li $t5, 48
        sb $t5, 0($s0)
        addiu $s0, $s0, 1
        addiu $t3, $t3, -1
        j rt_number_small_zeros
rt_number_small_digits:
        li $t4, 0
        j rt_number_fixed_fraction
rt_number_scientific:
        lbu $t5, 0($s3)
        sb $t5, 0($s0)
        addiu $s0, $s0, 1
        li $t4, 1
        beq $s2, $t4, rt_number_exponent
        li $t5, 46
        sb $t5, 0($s0)
        addiu $s0, $s0, 1
rt_number_scientific_fraction:
        bge $t4, $s2, rt_number_exponent
        addu $t6, $s3, $t4
        lbu $t5, 0($t6)
        sb $t5, 0($s0)
        addiu $s0, $s0, 1
        addiu $t4, $t4, 1
        j rt_number_scientific_fraction
rt_number_exponent:
        li $t5, 101
        sb $t5, 0($s0)
        li $t5, 43
        bgez $s1, rt_number_exponent_sign
        li $t5, 45
        sub $s1, $zero, $s1
rt_number_exponent_sign:
        sb $t5, 1($s0)
        addiu $s0, $s0, 2
        li $t0, 10
        bge $s1, $t0, rt_number_exponent_digits
        li $t5, 48
        sb $t5, 0($s0)
        addiu $s0, $s0, 1
rt_number_exponent_digits:
        mtc1 $s1, $f12
        cvt.d.w $f12, $f12
        move $a0, $s0
        jal rt_write_integer
        move $s0, $v0
rt_number_finish:
        sb $zero, 0($s0)
        la $a0, rt_numbuf
        jal rt_string_from_cstr
        lw $ra, 0($sp)
        lw $s0, 4($sp)
        lw $s1, 8($sp)
        lw $s2, 12($sp)
        lw $s3, 16($sp)
        l.d $f20, 24($sp)
        l.d $f22, 32($sp)
        addiu $sp, $sp, 48
        jr $ra

# ---------------------------------------------------------------- math

# $f12: x, $f14: y. Returns x ^ y in $f0.
rt_pow:
        addiu $sp, $sp, -24
        sw $ra, 0($sp)
        s.d $f20, 8($sp)
        s.d $f22, 16($sp)
        mov.d $f20, $f12
        mov.d $f22, $f14
        # Integer exponents by repeated squaring, which is exact when the
        # result is representable.
        mov.d $f12, $f22
        jal rt_is_integer
        beqz $v0, rt_pow_general
        li.d $f8, 2147483647.0
        abs.d $f10, $f22
        c.lt.d $f8, $f10
        bc1t rt_pow_general
        trunc.w.d $f8, $f22
        mfc1 $t0, $f8
        li $t1, 0
        bgez $t0, rt_pow_positive
        li $t1, 1
        sub $t0, $zero, $t0
rt_pow_positive:
        li.d $f0, 1.0
        mov.d $f2, $f20
rt_pow_loop:
        beqz $t0, rt_pow_sign
        andi $t2, $t0, 1
        beqz $t2, rt_pow_square
        mul.d $f0, $f0, $f2
rt_pow_square:
        mul.d $f2, $f2, $f2
        srl $t0, $t0, 1
        j rt_pow_loop
rt_pow_sign:
        beqz $t1, rt_pow_done
        li.d $f2, 1.0
        div.d $f0, $f2, $f0
        j rt_pow_done
rt_pow_general:
        # x ^ y = exp(y log x)
        mov.d $f12, $f20
        jal rt_log_e
        mul.d $f12, $f0, $f22
        jal rt_exp
rt_pow_done:
        lw $ra, 0($sp)
        l.d $f20, 8($sp)
        l.d $f22, 16($sp)
        addiu $sp, $sp, 24
        jr $ra

# $f12: x, $f14: y. Returns x - trunc(x / y) y in $f0, like fmod.
rt_mod:
        addiu $sp, $sp, -24
        sw $ra, 0($sp)
        s.d $f20, 8($sp)
        s.d $f22, 16($sp)
        mov.d $f20, $f12
        mov.d $f22, $f14
        div.d $f12, $f20, $f22
        jal rt_trunc
        mul.d $f0, $f0, $f22
        sub.d $f0, $f20, $f0
        lw $ra, 0($sp)
        l.d $f20, 8($sp)
        l.d $f22, 16($sp)
        addiu $sp, $sp, 24
        jr $ra

# $f12: x. Returns e ^ x in $f0: x = k ln2 + r with |r| <= ln2 / 2, a Taylor
# series for e ^ r, scaled by 2 ^ k.
rt_exp:
        addiu $sp, $sp, -24
        sw $ra, 0($sp)
        s.d $f20, 8($sp)
        s.d $f22, 16($sp)
        c.eq.d $f12, $f12
        bc1f rt_exp_nan
        li.d $f8, 709.782712893384
        c.lt.d $f8, $f12
        bc1t rt_exp_infinity
        li.d $f8, -745.2
        c.lt.d $f12, $f8
        bc1t rt_exp_zero
        mov.d $f20, $f12
        li.d $f8, 1.4426950408889634
        mul.d $f12, $f20, $f8
        li.d $f8, 0.5
        add.d $f12, $f12, $f8
        jal rt_floor
        trunc.w.d $f8, $f0
        mfc1 $s7, $f8
        li.d $f8, 0.6931471803691238
        mul.d $f10, $f0, $f8
        sub.d $f20, $f20, $f10
        li.d $f8, 1.9082149292705877e-10
        mul.d $f10, $f0, $f8
        sub.d $f20, $f20, $f10
        # sum of r^n / n!, with Horner: 1 + r (1 + r/2 (1 + r/3 (...)))
        li.d $f0, 1.0
        li.d $f4, 20.0
        li.d $f6, 1.0
rt_exp_series:
        mul.d $f2, $f20, $f0
        div.d $f2, $f2, $f4
        add.d $f0, $f6, $f2
        sub.d $f4, $f4, $f6
        c.lt.d $f4, $f6
        bc1f rt_exp_series
        # times 2 ^ k
        li.d $f8, 2.0
        bgez $s7, rt_exp_scale
        li.d $f8, 0.5
        sub $s7, $zero, $s7
rt_exp_scale:
        beqz $s7, rt_exp_done
        mul.d $f0, $f0, $f8
        addiu $s7, $s7, -1
        j rt_exp_scale
rt_exp_nan:
        mov.d $f0, $f12
        j rt_exp_done
rt_exp_infinity:
        li.d $f0, 1.0e308
        li.d $f8, 10.0
        mul.d $f0, $f0, $f8
        j rt_exp_done
rt_exp_zero:
        li.d $f0, 0.0
rt_exp_done:
        lw $ra, 0($sp)
        l.d $f20, 8($sp)
        l.d $f22, 16($sp)
        addiu $sp, $sp, 24
        jr $ra

# $f12: x. Returns ln x in $f0: x = m 2^k with m in [sqrt(2)/2, sqrt(2)], and
# ln m = 2 atanh((m - 1) / (m + 1)).
rt_log_e:
        c.eq.d $f12, $f12
        bc1f rt_log_nan
        li.d $f8, 0.0
        c.lt.d $f12, $f8
        bc1t rt_log_nan
        c.eq.d $f12, $f8
        bc1t rt_log_minus_infinity
        sub.d $f8, $f12, $f12
        c.eq.d $f8, $f8
        bc1f rt_log_infinity
        mov.d $f2, $f12
        li $t0, 0
        li.d $f4, 2.0
        li.d $f6, 1.0
rt_log_halve:
        c.le.d $f4, $f2
        bc1f rt_log_double
        li.d $f8, 0.5
        mul.d $f2, $f2, $f8
        addiu $t0, $t0, 1
        j rt_log_halve
rt_log_double:
        c.lt.d $f2, $f6
        bc1f rt_log_center
        mul.d $f2, $f2, $f4
        addiu $t0, $t0, -1
        j rt_log_double
rt_log_center:
        li.d $f8, 1.4142135623730951
        c.lt.d $f8, $f2
        bc1f rt_log_series_start
        li.d $f8, 0.5
        mul.d $f2, $f2, $f8
        addiu $t0, $t0, 1
rt_log_series_start:
        # s = (m - 1) / (m + 1); ln m = 2 s (1 + s^2/3 + s^4/5 + ...), with
        # Horner over s^2 from the 41st power down.
        sub.d $f8, $f2, $f6
        add.d $f10, $f2, $f6
        div.d $f8, $f8, $f10
        mul.d $f10, $f8, $f8
        li.d $f16, 41.0
        div.d $f0, $f6, $f16
rt_log_series:
        sub.d $f16, $f16, $f4
        mul.d $f0, $f0, $f10
        div.d $f18, $f6, $f16
        add.d $f0, $f0, $f18
        c.lt.d $f6, $f16
        bc1t rt_log_series
        mul.d $f0, $f0, $f8
        add.d $f0, $f0, $f0
        mtc1 $t0, $f8
        cvt.d.w $f8, $f8
        li.d $f10, 0.6931471805599453
        mul.d $f8, $f8, $f10
        add.d $f0, $f0, $f8
        jr $ra
rt_log_nan:
        li $t0, 0
        li $t1, 0x7FF80000
        mtc1 $t0, $f0
        mtc1 $t1, $f1
        jr $ra
rt_log_minus_infinity:
        li.d $f0, -1.0e308
        li.d $f8, 10.0
        mul.d $f0, $f0, $f8
        jr $ra
rt_log_infinity:
        mov.d $f0, $f12
        jr $ra

# $f12: x. Returns x reduced to [-pi, pi] in $f12.
rt_reduce_angle:
        addiu $sp, $sp, -16
        sw $ra, 0($sp)
        s.d $f20, 8($sp)
        mov.d $f20, $f12
        li.d $f8, 0.15915494309189535
        mul.d $f12, $f20, $f8
        li.d $f8, 0.5
        add.d $f12, $f12, $f8
        jal rt_floor
        li.d $f8, 6.283185307179586
        mul.d $f8, $f0, $f8
        sub.d $f12, $f20, $f8
        li.d $f8, 2.4492935982947064e-16
        mul.d $f8, $f0, $f8
        sub.d $f12, $f12, $f8
        lw $ra, 0($sp)
        l.d $f20, 8($sp)
        addiu $sp, $sp, 16
        jr $ra

# $f12: r in [-pi/2, pi/2]. Returns sin r in $f0 with a Taylor series in
# Horner form: r (1 - r^2/(2 3) (1 - r^2/(4 5) (1 - ...))).
rt_sin_series:
        mul.d $f10, $f12, $f12
        li.d $f0, 1.0
        li.d $f6, 1.0
        li.d $f4, 40.0
rt_sin_series_loop:
        # p = 1 - r^2 p / (k (k + 1)), k = 40, 38, ..., 2
        add.d $f8, $f4, $f6
        mul.d $f8, $f8, $f4
        mul.d $f2, $f10, $f0
        div.d $f2, $f2, $f8
        sub.d $f0, $f6, $f2
        sub.d $f4, $f4, $f6
        sub.d $f4, $f4, $f6
        c.lt.d $f4, $f6
        bc1f rt_sin_series_loop
        mul.d $f0, $f0, $f12
        jr $ra

# $f12: r in [-pi/2, pi/2]. Returns cos r in $f0 with a Taylor series in
# Horner form: 1 - r^2/(1 2) (1 - r^2/(3 4) (1 - ...)).
rt_cos_series:
        mul.d $f10, $f12, $f12
        li.d $f0, 1.0
        li.d $f6, 1.0
        li.d $f4, 40.0
rt_cos_series_loop:
        # p = 1 - r^2 p / ((k - 1) k), k = 40, 38, ..., 2
        sub.d $f8, $f4, $f6
        mul.d $f8, $f8, $f4
        mul.d $f2, $f10, $f0
        div.d $f2, $f2, $f8
        sub.d $f0, $f6, $f2
        sub.d $f4, $f4, $f6
        sub.d $f4, $f4, $f6
        c.lt.d $f4, $f6
        bc1f rt_cos_series_loop
        jr $ra

# $f12: x. Returns sin x in $f0.
rt_sin:
        addiu $sp, $sp, -8
        sw $ra, 0($sp)
        jal rt_reduce_angle
        # sin(r) = sin(pi - r) brings r to [-pi/2, pi/2]
        li.d $f8, 1.5707963267948966
        c.lt.d $f8, $f12
        bc1f rt_sin_low
        li.d $f8, 3.141592653589793
        sub.d $f12, $f8, $f12
        j rt_sin_eval
rt_sin_low:
        li.d $f8, -1.5707963267948966
        c.lt.d $f12, $f8
        bc1f rt_sin_eval
        li.d $f8, -3.141592653589793
        sub.d $f12, $f8, $f12
rt_sin_eval:
        jal rt_sin_series
        lw $ra, 0($sp)
        addiu $sp, $sp, 8
        jr $ra

# $f12: x. Returns cos x in $f0.
rt_cos:
        addiu $sp, $sp, -8
        sw $ra, 0($sp)
        jal rt_reduce_angle
        # cos(r) = -cos(pi - |r|) for |r| > pi/2
        abs.d $f12, $f12
        li.d $f8, 1.5707963267948966
        c.lt.d $f8, $f12
        bc1f rt_cos_eval
        li.d $f8, 3.141592653589793
        sub.d $f12, $f8, $f12
        jal rt_cos_series
        neg.d $f0, $f0
        j rt_cos_done
rt_cos_eval:
        jal rt_cos_series
rt_cos_done:
        lw $ra, 0($sp)
        addiu $sp, $sp, 8
        jr $ra

# ---------------------------------------------------------------- natives

# The natives follow the HULK convention: argument i of n is at
# 8 + 8 (n - 1 - i)($fp) and the result goes in $v0/$v1.

h_Object_dtoString:
        addiu $sp, $sp, -8
        sw $ra, 4($sp)
        sw $fp, 0($sp)
        move $fp, $sp
        lw $a0, 8($fp)
        lw $a1, 12($fp)
        srl $t0, $a1, 16
        li $t1, 0xFFFA
        bne $t0, $t1, h_Object_dtoString_text
        lw $t2, 0($a0)
        lw $t3, 4($t2)
        la $v0, rt_str_function
        li $t1, 1
        beq $t3, $t1, h_Object_dtoString_done
        bnez $t3, h_Object_dtoString_text
        # An object: the name of its type.
        lw $a0, 0($t2)
        jal rt_string_from_cstr
        j h_Object_dtoString_done
h_Object_dtoString_text:
        jal rt_to_string
h_Object_dtoString_done:
        li $v1, 0xFFFA0000
        j rt_native_return

h_Object_dequals:
        addiu $sp, $sp, -8
        sw $ra, 4($sp)
        sw $fp, 0($sp)
        move $fp, $sp
        lw $a0, 16($fp)
        lw $a1, 20($fp)
        lw $a2, 8($fp)
        lw $a3, 12($fp)
        jal rt_same
        li $v1, 0xFFF90000
        j rt_native_return

# Numbers hash to themselves, Booleans to 0 or 1, strings with FNV-1a and
# references to their address.
h_Object_dhash:
        addiu $sp, $sp, -8
        sw $ra, 4($sp)
        sw $fp, 0($sp)
        move $fp, $sp
        lw $a0, 8($fp)
        lw $a1, 12($fp)
        jal rt_is_number
        bnez $v0, h_Object_dhash_number
        srl $t0, $a1, 16
        li $t1, 0xFFF9
        beq $t0, $t1, h_Object_dhash_integer
        li $t1, 0xFFFB
        beq $t0, $t1, h_Object_dhash_null
        lw $t2, 0($a0)
        la $t3, ht_String
        bne $t2, $t3, h_Object_dhash_unsigned
        lw $t4, 4($a0)
        addiu $t5, $a0, 8
        li $a0, 0x811c9dc5
        li $t6, 0x01000193
h_Object_dhash_fnv:
        beqz $t4, h_Object_dhash_unsigned
        lbu $t7, 0($t5)
        xor $a0, $a0, $t7
        multu $a0, $t6
        mflo $a0
        addiu $t5, $t5, 1
        addiu $t4, $t4, -1
        j h_Object_dhash_fnv
h_Object_dhash_unsigned:
        # An unsigned 32-bit number.
        mtc1 $a0, $f0
        cvt.d.w $f0, $f0
        bgez $a0, h_Object_dhash_result
        li.d $f2, 4294967296.0
        add.d $f0, $f0, $f2
        j h_Object_dhash_result
h_Object_dhash_null:
        li $a0, 0
h_Object_dhash_integer:
        mtc1 $a0, $f0
        cvt.d.w $f0, $f0
h_Object_dhash_result:
        mfc1 $v0, $f0
        mfc1 $v1, $f1
        j rt_native_return
h_Object_dhash_number:
        move $v0, $a0
        move $v1, $a1
        j rt_native_return

# The number of characters: the bytes that do not continue a UTF-8 character.
h_String_dsize:
        addiu $sp, $sp, -8
        sw $ra, 4($sp)
        sw $fp, 0($sp)
        move $fp, $sp
        lw $t0, 8($fp)
        lw $t1, 4($t0)
        addiu $t0, $t0, 8
        li $t2, 0
h_String_dsize_loop:
        beqz $t1, h_String_dsize_done
        lbu $t3, 0($t0)
        andi $t3, $t3, 0xC0
        li $t4, 0x80
        beq $t3, $t4, h_String_dsize_next
        addiu $t2, $t2, 1
h_String_dsize_next:
        addiu $t0, $t0, 1
        addiu $t1, $t1, -1
        j h_String_dsize_loop
h_String_dsize_done:
        mtc1 $t2, $f0
        cvt.d.w $f0, $f0
        mfc1 $v0, $f0
        mfc1 $v1, $f1
        j rt_native_return

h_Vector_dsize:
        addiu $sp, $sp, -8
        sw $ra, 4($sp)
        sw $fp, 0($sp)
        move $fp, $sp
        lw $t0, 8($fp)
        lw $t1, 4($t0)
        mtc1 $t1, $f0
        cvt.d.w $f0, $f0
        mfc1 $v0, $f0
        mfc1 $v1, $f1
        j rt_native_return

h_Vector_dnext:
        addiu $sp, $sp, -8
        sw $ra, 4($sp)
        sw $fp, 0($sp)
        move $fp, $sp
        lw $t0, 8($fp)
        lw $t1, 4($t0)
        lw $t2, 12($t0)
        addiu $t2, $t2, 1
        ble $t2, $t1, h_Vector_dnext_store
        move $t2, $t1
h_Vector_dnext_store:
        sw $t2, 12($t0)
        slt $v0, $t2, $t1
        li $v1, 0xFFF90000
        j rt_native_return

h_Vector_dcurrent:
        addiu $sp, $sp, -8
        sw $ra, 4($sp)
        sw $fp, 0($sp)
        move $fp, $sp
        lw $a0, 8($fp)
        lw $a1, 12($fp)
        lw $t0, 12($a0)
        mtc1 $t0, $f0
        cvt.d.w $f0, $f0
        mfc1 $a2, $f0
        mfc1 $a3, $f1
        jal rt_index
        lw $v1, 4($v0)
        lw $v0, 0($v0)
        j rt_native_return

h_Vector_dgetIndex:
        addiu $sp, $sp, -8
        sw $ra, 4($sp)
        sw $fp, 0($sp)
        move $fp, $sp
        lw $a0, 16($fp)
        lw $a1, 20($fp)
        lw $a2, 8($fp)
        lw $a3, 12($fp)
        jal rt_index
        lw $v1, 4($v0)
        lw $v0, 0($v0)
        j rt_native_return

h__Sis__vector:
        addiu $sp, $sp, -8
        sw $ra, 4($sp)
        sw $fp, 0($sp)
        move $fp, $sp
        lw $a0, 8($fp)
        lw $a1, 12($fp)
        li $v0, 0
        srl $t0, $a1, 16
        li $t1, 0xFFFA
        bne $t0, $t1, h__Sis__vector_done
        lw $t2, 0($a0)
        lw $t3, 4($t2)
        li $t1, 3
        bne $t3, $t1, h__Sis__vector_done
        li $v0, 1
h__Sis__vector_done:
        li $v1, 0xFFF90000
        j rt_native_return

# Appends an element, doubling the capacity when it is full.
h__Spush:
        addiu $sp, $sp, -8
        sw $ra, 4($sp)
        sw $fp, 0($sp)
        move $fp, $sp
        addiu $sp, $sp, -8
        sw $s0, 0($sp)
        lw $s0, 16($fp)
        lw $t0, 4($s0)
        lw $t1, 8($s0)
        blt $t0, $t1, h__Spush_store
        sll $a0, $t1, 4
        jal rt_alloc_raw
        lw $t0, 4($s0)
        lw $t1, 16($s0)
        move $t2, $v0
        sll $t3, $t0, 1
h__Spush_copy:
        beqz $t3, h__Spush_grown
        lw $t4, 0($t1)
        sw $t4, 0($t2)
        addiu $t1, $t1, 4
        addiu $t2, $t2, 4
        addiu $t3, $t3, -1
        j h__Spush_copy
h__Spush_grown:
        sw $v0, 16($s0)
        lw $t1, 8($s0)
        sll $t1, $t1, 1
        sw $t1, 8($s0)
h__Spush_store:
        lw $t0, 4($s0)
        lw $t1, 16($s0)
        sll $t2, $t0, 3
        addu $t1, $t1, $t2
        lw $t3, 8($fp)
        lw $t4, 12($fp)
        sw $t3, 0($t1)
        sw $t4, 4($t1)
        addiu $t0, $t0, 1
        sw $t0, 4($s0)
        lw $s0, 0($sp)
        li $v0, 0
        li $v1, 0xFFFB0000
        j rt_native_return

h__Sconcat:
        li $t9, 0
        j rt_native_concat
h__Sconcat__space:
        li $t9, 1
rt_native_concat:
        addiu $sp, $sp, -8
        sw $ra, 4($sp)
        sw $fp, 0($sp)
        move $fp, $sp
        addiu $sp, $sp, -24
        sw $s0, 0($sp)
        sw $s1, 4($sp)
        sw $s2, 8($sp)
        move $s2, $t9
        lw $a0, 16($fp)
        lw $a1, 20($fp)
        jal rt_to_string
        move $s0, $v0
        # The first text is a root while the second one is computed.
        li $t0, 0xFFFA0000
        sw $s0, 16($sp)
        sw $t0, 20($sp)
        lw $a0, 8($fp)
        lw $a1, 12($fp)
        jal rt_to_string
        move $s1, $v0
        beqz $s2, rt_native_concat_join
        move $a0, $s0
        la $a1, rt_str_space
        jal rt_concat
        move $s0, $v0
rt_native_concat_join:
        move $a0, $s0
        move $a1, $s1
        jal rt_concat
        li $v1, 0xFFFA0000
        lw $s0, 0($sp)
        lw $s1, 4($sp)
        lw $s2, 8($sp)
        j rt_native_return

# Natives over numbers: argument in $f12, result in $f0.
h__Ssqrt:
        la $t9, rt_sqrt
        j rt_native_math
h__Ssin:
        la $t9, rt_sin
        j rt_native_math
h__Scos:
        la $t9, rt_cos
        j rt_native_math
h__Sexp:
        la $t9, rt_exp
rt_native_math:
        addiu $sp, $sp, -8
        sw $ra, 4($sp)
        sw $fp, 0($sp)
        move $fp, $sp
        lw $a0, 8($fp)
        lw $a1, 12($fp)
        jal rt_check_number
        l.d $f12, 8($fp)
        jalr $t9
        jal rt_normalize
        mfc1 $v0, $f0
        mfc1 $v1, $f1
        j rt_native_return

rt_sqrt:
        sqrt.d $f0, $f12
        jr $ra

# log(base, x) = ln x / ln base
h__Slog:
        addiu $sp, $sp, -8
        sw $ra, 4($sp)
        sw $fp, 0($sp)
        move $fp, $sp
        addiu $sp, $sp, -8
        s.d $f20, 0($sp)
        lw $a0, 16($fp)
        lw $a1, 20($fp)
        jal rt_check_number
        lw $a0, 8($fp)
        lw $a1, 12($fp)
        jal rt_check_number
        l.d $f12, 8($fp)
        jal rt_log_e
        mov.d $f20, $f0
        l.d $f12, 16($fp)
        jal rt_log_e
        div.d $f0, $f20, $f0
        jal rt_normalize
        l.d $f20, 0($sp)
        mfc1 $v0, $f0
        mfc1 $v1, $f1
        j rt_native_return

# A number in [0, 1), with xorshift32.
h__Srand:
        addiu $sp, $sp, -8
        sw $ra, 4($sp)
        sw $fp, 0($sp)
        move $fp, $sp
        lw $t0, rt_seed
        sll $t1, $t0, 13
        xor $t0, $t0, $t1
        srl $t1, $t0, 17
        xor $t0, $t0, $t1
        sll $t1, $t0, 5
        xor $t0, $t0, $t1
        sw $t0, rt_seed
        srl $t0, $t0, 1
        mtc1 $t0, $f0
        cvt.d.w $f0, $f0
        li.d $f2, 2147483648.0
        div.d $f0, $f0, $f2
        mfc1 $v0, $f0
        mfc1 $v1, $f1
        j rt_native_return

# The epilogue of the natives, which keeps $v0/$v1.
rt_native_return:
        move $sp, $fp
        lw $fp, 0($sp)
        lw $ra, 4($sp)
        addiu $sp, $sp, 8
        jr $ra
