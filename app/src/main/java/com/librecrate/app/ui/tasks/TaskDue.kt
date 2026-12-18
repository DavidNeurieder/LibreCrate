package com.librecrate.app.ui.tasks

import java.time.LocalDate
import java.time.format.DateTimeParseException

private val DUE_PAREN = Regex("""@due\((\d{4}-\d{2}-\d{2})\)""")
private val DUE_COLON = Regex("""\bdue:(\d{4}-\d{2}-\d{2})\b""")

fun parseTaskDueDate(text: String): LocalDate? {
    val raw = DUE_PAREN.find(text)?.groupValues?.getOrNull(1)
        ?: DUE_COLON.find(text)?.groupValues?.getOrNull(1)
        ?: return null
    return try {
        LocalDate.parse(raw)
    } catch (_: DateTimeParseException) {
        null
    }
}

fun stripTaskDueDate(text: String): String {
    return text.replace(DUE_PAREN, "")
        .replace(DUE_COLON, "")
        .replace(Regex("""\s{2,}"""), " ")
        .trim()
}
