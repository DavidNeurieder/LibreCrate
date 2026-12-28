package com.librecrate.app.ui.viewer

import android.graphics.Bitmap
import androidx.compose.foundation.Image
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.background
import androidx.compose.foundation.gestures.awaitEachGesture
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.aspectRatio
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.lazy.rememberLazyListState
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableFloatStateOf
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateMapOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.draw.clipToBounds
import androidx.compose.ui.graphics.ColorFilter
import androidx.compose.ui.graphics.ColorMatrix
import androidx.compose.ui.graphics.TransformOrigin
import androidx.compose.ui.graphics.asImageBitmap
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.input.pointer.PointerEventPass
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.compose.ui.unit.dp
import com.librecrate.app.data.PageFitMode
import com.librecrate.app.data.PdfPreferences
import com.librecrate.app.data.model.Document as LibreCrateDocument
import com.librecrate.app.reader.pdf.PdfDocumentReader
import com.librecrate.app.util.ErrorLogger
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext

private const val MAX_CACHED_PAGES = 4
private const val DEFAULT_PAGE_ASPECT = 3f / 4f

private val invertColorMatrix = ColorMatrix(
    floatArrayOf(
        -1f, 0f, 0f, 0f, 255f,
        0f, -1f, 0f, 0f, 255f,
        0f, 0f, -1f, 0f, 255f,
        0f, 0f, 0f, 1f, 0f,
    ),
)

@Composable
fun PdfViewer(
    file: java.io.File,
    document: LibreCrateDocument,
    initialPage: Int = 0,
    onPageChanged: (Int) -> Unit = {},
    pdfPreferences: PdfPreferences = PdfPreferences(),
    highlightQuery: String = "",
    highlightPage: Int = -1,
    isFullscreen: Boolean = false,
    onToggleFullscreen: () -> Unit = {},
) {
    val context = LocalContext.current
    val reader = remember { PdfDocumentReader(file.absolutePath) }
    val hudState = rememberFullscreenHudState(isFullscreen)

    DisposableEffect(Unit) {
        onDispose { reader.close() }
    }

    var pageCount by remember { mutableIntStateOf(document.pageCount) }
    val initialIndex = (initialPage - 1).coerceAtLeast(0)
    val listState = rememberLazyListState(initialFirstVisibleItemIndex = initialIndex)
    var currentPage by remember { mutableIntStateOf(1) }

    val renderedPages = remember { mutableStateMapOf<Int, Bitmap>() }
    var pageAspectRatio by remember { mutableFloatStateOf(DEFAULT_PAGE_ASPECT) }

    var scale by remember { mutableFloatStateOf(1f) }
    var translationX by remember { mutableFloatStateOf(0f) }

    var highlightRects by remember { mutableStateOf<List<PdfDocumentReader.PageHighlight>>(emptyList()) }
    val highlightPageIndex = highlightPage - 1
    LaunchedEffect(highlightQuery, highlightPageIndex, pageCount) {
        if (highlightQuery.isBlank() || highlightPageIndex < 0) {
            highlightRects = emptyList()
        } else {
            highlightRects = withContext(Dispatchers.IO) {
                reader.searchPageRects(highlightPageIndex, highlightQuery)
            }
        }
    }

    LaunchedEffect(Unit) {
        if (pageCount <= 0) {
            pageCount = withContext(Dispatchers.IO) {
                try {
                    reader.pageCount
                } catch (e: Exception) {
                    ErrorLogger.logWarning(context, "PdfViewer", "Failed to load page count", e)
                    0
                }
            }
        }
    }

    BoxWithConstraints(
        modifier = Modifier.fillMaxSize().clipToBounds(),
    ) {
        val density = LocalDensity.current
        val layoutWidthPx = with(density) { maxWidth.toPx() }.toInt()

        LaunchedEffect(listState.firstVisibleItemIndex, pageCount) {
            currentPage = listState.firstVisibleItemIndex + 1
            onPageChanged(currentPage)
            if (pageCount <= 0) return@LaunchedEffect
            val start = maxOf(0, listState.firstVisibleItemIndex - 2)
            val end = minOf(pageCount - 1, listState.firstVisibleItemIndex + 5)
            for (i in start..end) {
                if (i !in renderedPages) {
                    withContext(Dispatchers.IO) {
                        try {
                            val bitmap = reader.renderPageBitmap(i, targetWidthPx = layoutWidthPx)
                            renderedPages[i] = bitmap
                            if (i == start) {
                                pageAspectRatio = bitmap.width.toFloat() / bitmap.height.toFloat()
                            }
                        } catch (e: Exception) {
                            ErrorLogger.logWarning(context, "PdfViewer", "Failed to render page $i", e)
                        }
                    }
                }
            }
            if (renderedPages.size > MAX_CACHED_PAGES) {
                val visible = (start..end).toSet()
                val toEvict = renderedPages.keys
                    .filter { it !in visible }
                    .sorted()
                    .take(renderedPages.size - MAX_CACHED_PAGES)
                toEvict.forEach { renderedPages.remove(it)?.recycle() }
            }
        }

        if (pageCount > 0) {
            LazyColumn(
                state = listState,
                modifier = Modifier
                    .fillMaxSize()
                    .pointerInput(hudState) {
                        awaitPointerEventScope {
                            while (true) {
                                awaitPointerEvent(PointerEventPass.Initial)
                                hudState.onActivity()
                            }
                        }
                    }
                    .graphicsLayer(
                        scaleX = scale,
                        scaleY = scale,
                        translationX = translationX,
                        transformOrigin = TransformOrigin(0.5f, 0f),
                    )
                    .pointerInput(Unit) {
                        awaitEachGesture {
                            var initialSpan = 0f
                            var prevPanPos = Offset.Zero
                            var hasPrevPanPos = false

                            while (true) {
                                val event = awaitPointerEvent(PointerEventPass.Initial)
                                val pressed = event.changes.filter { ch -> ch.pressed }

                                if (pressed.isEmpty()) break

                                if (pressed.size >= 2) {
                                    for (ch in event.changes) { ch.consume() }

                                    val p0 = pressed[0].position
                                    val p1 = pressed[1].position
                                    val span = (p0 - p1).getDistance()

                                    if (initialSpan == 0f) {
                                        initialSpan = span
                                    } else {
                                        scale = (scale * span / initialSpan).coerceIn(1f, 5f)
                                        initialSpan = span
                                        if (scale <= 1f) translationX = 0f
                                    }
                                } else if (pressed.size == 1 && scale > 1f) {
                                    for (ch in event.changes) { ch.consume() }
                                    val pos = pressed[0].position
                                    if (!hasPrevPanPos) {
                                        prevPanPos = pos
                                        hasPrevPanPos = true
                                    } else {
                                        listState.dispatchRawDelta(-(pos.y - prevPanPos.y))
                                        val dx = (pos.x - prevPanPos.x) * scale
                                        val maxPanX = (scale - 1f) * layoutWidthPx / 2f
                                        translationX = (translationX + dx).coerceIn(-maxPanX, maxPanX)
                                        prevPanPos = pos
                                    }
                                }
                            }
                        }
                    },
            ) {
                items(pageCount, key = { it }) { index ->
                    val bitmap = renderedPages[index]
                    if (bitmap != null) {
                        val pageContentScale = when (pdfPreferences.pageFitMode) {
                            PageFitMode.FIT_WIDTH -> ContentScale.FillWidth
                            PageFitMode.FIT_PAGE -> ContentScale.Fit
                            PageFitMode.ACTUAL_SIZE -> ContentScale.None
                        }
                        val pageColorFilter = if (pdfPreferences.nightMode) {
                            ColorFilter.colorMatrix(invertColorMatrix)
                        } else null
                        val pageBg = if (pdfPreferences.nightMode) {
                            androidx.compose.ui.graphics.Color(0xFF1A1A1A)
                        } else {
                            androidx.compose.ui.graphics.Color.White
                        }

                        Box(
                            modifier = Modifier
                                .fillMaxWidth()
                                .padding(vertical = 4.dp)
                                .background(pageBg)
                        ) {
                            Image(
                                bitmap = bitmap.asImageBitmap(),
                                contentDescription = "Page ${index + 1}",
                                modifier = Modifier
                                    .fillMaxWidth()
                                    .clearAndSetSemantics { },
                                contentScale = pageContentScale,
                                colorFilter = pageColorFilter,
                            )
                            if (index == highlightPageIndex && highlightRects.isNotEmpty()) {
                                Canvas(modifier = Modifier.matchParentSize()) {
                                    val c = androidx.compose.ui.graphics.Color(1f, 0.92f, 0.23f, 0.35f)
                                    highlightRects.forEach { r ->
                                        drawRect(
                                            color = c,
                                            topLeft = Offset(r.left * size.width, r.top * size.height),
                                            size = Size(
                                                ((r.right - r.left) * size.width).coerceAtLeast(0f),
                                                ((r.bottom - r.top) * size.height).coerceAtLeast(0f),
                                            ),
                                        )
                                    }
                                }
                            }
                        }
                    } else {
                        Box(
                            modifier = Modifier
                                .fillMaxWidth()
                                .aspectRatio(pageAspectRatio)
                                .padding(vertical = 4.dp),
                        )
                    }
                }
            }

            if (!isFullscreen) {
                Text(
                    text = "Page $currentPage of $pageCount",
                    style = MaterialTheme.typography.labelMedium,
                    color = MaterialTheme.colorScheme.onSurfaceVariant,
                    modifier = Modifier
                        .align(Alignment.BottomCenter)
                        .padding(16.dp),
                )
            }
            FullscreenHud(
                visible = isFullscreen && hudState.visible,
                pageLabel = "Page $currentPage of $pageCount",
                onExit = onToggleFullscreen,
                modifier = Modifier.align(Alignment.TopCenter),
            )
        } else {
            CircularProgressIndicator(
                modifier = Modifier.align(Alignment.Center),
            )
        }
    }
}
