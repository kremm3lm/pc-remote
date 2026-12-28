package com.pcremote.app

import android.content.Context
import android.graphics.Bitmap
import android.graphics.Canvas
import android.graphics.Color
import android.graphics.Paint
import android.graphics.Path
import android.graphics.RectF
import android.util.AttributeSet
import android.view.HapticFeedbackConstants
import android.view.MotionEvent
import android.view.View
import android.view.ViewConfiguration
import kotlin.math.hypot
import kotlin.math.min

/**
 * Lightweight remote screen: draws the latest JPEG frame (fitted, rounded)
 * and turns touch gestures into mouse/keyboard commands:
 *   tap = left click, long press = right click, drag = mouse drag,
 *   two-finger vertical drag = wheel scroll.
 */
class RemoteScreenView @JvmOverloads constructor(
    context: Context,
    attrs: AttributeSet? = null
) : View(context, attrs) {

    interface Listener {
        fun onTap(x: Float, y: Float)
        fun onRightClick(x: Float, y: Float)
        fun onDragStart(x: Float, y: Float)
        fun onDragMove(x: Float, y: Float)
        fun onDragEnd()
        fun onScroll(steps: Int)
    }

    var listener: Listener? = null

    /** In Remote fullscreen the view fills the height given by the parent. */
    var fillParentHeight = false

    private val density = resources.displayMetrics.density
    private val scaledDensity = resources.displayMetrics.scaledDensity
    private val cornerRadius = 14f * density
    private val touchSlop = ViewConfiguration.get(context).scaledTouchSlop.toFloat()

    private val bitmapPaint = Paint(Paint.ANTI_ALIAS_FLAG or Paint.FILTER_BITMAP_FLAG)
    private val borderPaint = Paint(Paint.ANTI_ALIAS_FLAG).apply {
        style = Paint.Style.STROKE
        strokeWidth = 1f * density
        color = 0xFF1F2A3C.toInt()
    }
    private val placeholderIconPaint = Paint(Paint.ANTI_ALIAS_FLAG).apply {
        style = Paint.Style.STROKE
        strokeWidth = 1.6f * density
        strokeCap = Paint.Cap.ROUND
        strokeJoin = Paint.Join.ROUND
        color = 0xFF334155.toInt()
    }
    private val placeholderTextPaint = Paint(Paint.ANTI_ALIAS_FLAG).apply {
        color = 0xFF64748B.toInt()
        textAlign = Paint.Align.CENTER
        textSize = 12.5f * scaledDensity
    }
    private val clipPath = Path()
    private val drawRect = RectF()

    private var bitmap: Bitmap? = null

    // Gesture state
    private var mode = MODE_NONE
    private var downX = 0f
    private var downY = 0f
    private var downNormX = 0.5f
    private var downNormY = 0.5f
    private var lastCentroidY = 0f
    private var scrollAccum = 0f
    private var lastDragSentAt = 0L

    private val longPressRunnable = Runnable {
        if (mode == MODE_UNDECIDED) {
            mode = MODE_HANDLED
            performHapticFeedback(HapticFeedbackConstants.LONG_PRESS)
            listener?.onRightClick(downNormX, downNormY)
        }
    }

    fun swapFrame(newBitmap: Bitmap): Bitmap? {
        val old = bitmap
        bitmap = newBitmap
        requestLayout()
        invalidate()
        return old
    }

    fun clearFrame(): Bitmap? {
        val old = bitmap
        bitmap = null
        requestLayout()
        invalidate()
        return old
    }

    override fun onDetachedFromWindow() {
        removeCallbacks(longPressRunnable)
        super.onDetachedFromWindow()
    }

    override fun onMeasure(widthMeasureSpec: Int, heightMeasureSpec: Int) {
        val width = MeasureSpec.getSize(widthMeasureSpec)
        if (fillParentHeight && MeasureSpec.getMode(heightMeasureSpec) != MeasureSpec.UNSPECIFIED) {
            setMeasuredDimension(width, MeasureSpec.getSize(heightMeasureSpec))
            return
        }
        val current = bitmap
        val aspect = if (current != null && current.width > 0) {
            current.height.toFloat() / current.width.toFloat()
        } else {
            9f / 16f
        }
        val height = (width * aspect).toInt().coerceAtLeast((120f * density).toInt())
        setMeasuredDimension(width, height)
    }

    private fun computeFitRect(): RectF {
        val w = width.toFloat()
        val h = height.toFloat()
        val current = bitmap
        if (current == null || current.isRecycled || w <= 0f || h <= 0f) {
            return RectF(0f, 0f, w, h)
        }
        val scale = min(w / current.width.toFloat(), h / current.height.toFloat())
        val dw = current.width * scale
        val dh = current.height * scale
        val left = (w - dw) / 2f
        val top = (h - dh) / 2f
        return RectF(left, top, left + dw, top + dh)
    }

    override fun onDraw(canvas: Canvas) {
        val w = width.toFloat()
        val h = height.toFloat()
        if (w <= 0f || h <= 0f) return

        clipPath.reset()
        clipPath.addRoundRect(0f, 0f, w, h, cornerRadius, cornerRadius, Path.Direction.CW)
        val save = canvas.save()
        canvas.clipPath(clipPath)
        canvas.drawColor(0xFF06090F.toInt())

        val current = bitmap
        if (current != null && !current.isRecycled) {
            val rect = computeFitRect()
            canvas.drawBitmap(current, null, rect, bitmapPaint)
        } else {
            // Line-art monitor placeholder (no emoji).
            val bw = 46f * density
            val bh = 30f * density
            val left = w / 2f - bw / 2f
            val top = h / 2f - 28f * density
            val r = 3.5f * density
            drawRect.set(left, top, left + bw, top + bh)
            canvas.drawRoundRect(drawRect, r, r, placeholderIconPaint)
            val cx = w / 2f
            val standTop = top + bh
            canvas.drawLine(cx, standTop, cx, standTop + 7f * density, placeholderIconPaint)
            canvas.drawLine(cx - 9f * density, standTop + 7f * density, cx + 9f * density, standTop + 7f * density, placeholderIconPaint)
            canvas.drawText(context.getString(R.string.remote_waiting), cx, h / 2f + 30f * density, placeholderTextPaint)
        }
        canvas.restoreToCount(save)

        val inset = borderPaint.strokeWidth / 2f
        drawRect.set(inset, inset, w - inset, h - inset)
        canvas.drawRoundRect(drawRect, cornerRadius, cornerRadius, borderPaint)
    }

    private fun normalize(tx: Float, ty: Float): Pair<Float, Float>? {
        val rect = computeFitRect()
        if (rect.width() <= 0f || rect.height() <= 0f) return null
        if (tx < rect.left - touchSlop || tx > rect.right + touchSlop ||
            ty < rect.top - touchSlop || ty > rect.bottom + touchSlop
        ) {
            return null
        }
        val nx = ((tx - rect.left) / rect.width()).coerceIn(0f, 1f)
        val ny = ((ty - rect.top) / rect.height()).coerceIn(0f, 1f)
        return nx to ny
    }

    private fun centroidY(event: MotionEvent, excludeIndex: Int): Float {
        var sum = 0f
        var count = 0
        for (i in 0 until event.pointerCount) {
            if (i == excludeIndex) continue
            sum += event.getY(i)
            count++
        }
        return if (count > 0) sum / count else event.y
    }

    override fun onTouchEvent(event: MotionEvent): Boolean {
        when (event.actionMasked) {
            MotionEvent.ACTION_DOWN -> {
                val point = normalize(event.x, event.y) ?: return false
                downX = event.x
                downY = event.y
                downNormX = point.first
                downNormY = point.second
                mode = MODE_UNDECIDED
                scrollAccum = 0f
                parent?.requestDisallowInterceptTouchEvent(true)
                removeCallbacks(longPressRunnable)
                postDelayed(longPressRunnable, LONG_PRESS_MS)
                return true
            }

            MotionEvent.ACTION_POINTER_DOWN -> {
                removeCallbacks(longPressRunnable)
                if (mode == MODE_DRAG) {
                    listener?.onDragEnd()
                }
                mode = MODE_SCROLL
                scrollAccum = 0f
                lastCentroidY = centroidY(event, -1)
                return true
            }

            MotionEvent.ACTION_MOVE -> {
                when (mode) {
                    MODE_UNDECIDED -> {
                        val dx = event.x - downX
                        val dy = event.y - downY
                        if (hypot(dx.toDouble(), dy.toDouble()) > touchSlop) {
                            removeCallbacks(longPressRunnable)
                            mode = MODE_DRAG
                            lastDragSentAt = 0L
                            listener?.onDragStart(downNormX, downNormY)
                            val point = normalize(event.x, event.y)
                            if (point != null) {
                                lastDragSentAt = event.eventTime
                                listener?.onDragMove(point.first, point.second)
                            }
                        }
                    }

                    MODE_DRAG -> {
                        if (event.pointerCount == 1) {
                            // Cap at ~45 updates/sec to keep it smooth and light.
                            if (event.eventTime - lastDragSentAt >= 22L) {
                                val point = normalize(event.x, event.y)
                                if (point != null) {
                                    lastDragSentAt = event.eventTime
                                    listener?.onDragMove(point.first, point.second)
                                }
                            }
                        }
                    }

                    MODE_SCROLL -> {
                        if (event.pointerCount >= 2) {
                            val cy = centroidY(event, -1)
                            val dy = cy - lastCentroidY
                            lastCentroidY = cy
                            scrollAccum += dy
                            val stepPx = 26f * density
                            val steps = (scrollAccum / stepPx).toInt()
                            if (steps != 0) {
                                scrollAccum -= steps * stepPx
                                listener?.onScroll(steps)
                            }
                        }
                    }
                }
                return true
            }

            MotionEvent.ACTION_POINTER_UP -> {
                if (mode == MODE_SCROLL) {
                    if (event.pointerCount - 1 >= 2) {
                        lastCentroidY = centroidY(event, event.actionIndex)
                        scrollAccum = 0f
                    } else {
                        mode = MODE_HANDLED
                    }
                }
                return true
            }

            MotionEvent.ACTION_UP -> {
                removeCallbacks(longPressRunnable)
                when (mode) {
                    MODE_UNDECIDED -> {
                        listener?.onTap(downNormX, downNormY)
                        performClick()
                    }
                    MODE_DRAG -> listener?.onDragEnd()
                }
                mode = MODE_NONE
                parent?.requestDisallowInterceptTouchEvent(false)
                return true
            }

            MotionEvent.ACTION_CANCEL -> {
                removeCallbacks(longPressRunnable)
                if (mode == MODE_DRAG) listener?.onDragEnd()
                mode = MODE_NONE
                parent?.requestDisallowInterceptTouchEvent(false)
                return true
            }
        }
        return super.onTouchEvent(event)
    }

    override fun performClick(): Boolean {
        super.performClick()
        return true
    }

    companion object {
        private const val MODE_NONE = 0
        private const val MODE_UNDECIDED = 1
        private const val MODE_DRAG = 2
        private const val MODE_SCROLL = 3
        private const val MODE_HANDLED = 4
        private const val LONG_PRESS_MS = 420L
    }
}
