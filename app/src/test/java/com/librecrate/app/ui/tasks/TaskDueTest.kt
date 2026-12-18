package com.librecrate.app.ui.tasks

import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Test
import java.time.LocalDate

class TaskDueTest {
    @Test
    fun `parses due date in paren syntax`() {
        assertEquals(LocalDate.of(2026, 4, 20), parseTaskDueDate("Buy milk @due(2026-04-20)"))
    }

    @Test
    fun `parses due date in colon syntax`() {
        assertEquals(LocalDate.of(2026, 4, 20), parseTaskDueDate("Buy milk due:2026-04-20"))
    }

    @Test
    fun `returns null when no due date`() {
        assertNull(parseTaskDueDate("Buy milk"))
    }

    @Test
    fun `strips due date from text`() {
        assertEquals("Buy milk", stripTaskDueDate("Buy milk @due(2026-04-20)"))
    }
}
