package com.pcremote.app

import android.Manifest
import android.app.Activity
import android.content.ActivityNotFoundException
import android.content.ClipData
import android.content.ClipboardManager
import android.content.Context
import android.content.Intent
import android.content.SharedPreferences
import android.content.pm.ActivityInfo
import android.content.pm.PackageManager
import android.content.res.ColorStateList
import android.content.res.Configuration
import android.graphics.Bitmap
import android.graphics.BitmapFactory
import android.graphics.Color
import android.graphics.ImageFormat
import android.graphics.Matrix
import android.graphics.SurfaceTexture
import android.graphics.Typeface
import android.hardware.camera2.CameraCaptureSession
import android.hardware.camera2.CameraCharacteristics
import android.hardware.camera2.CameraDevice
import android.hardware.camera2.CameraManager
import android.hardware.camera2.CameraMetadata
import android.hardware.camera2.CaptureRequest
import android.media.ImageReader
import android.net.Uri
import android.os.Build
import android.os.Bundle
import android.os.Handler
import android.os.HandlerThread
import android.os.Looper
import android.os.SystemClock
import android.provider.OpenableColumns
import android.text.Editable
import android.text.SpannableStringBuilder
import android.text.Spanned
import android.text.TextWatcher
import android.text.method.PasswordTransformationMethod
import android.text.style.ForegroundColorSpan
import android.text.style.StyleSpan
import android.util.Size
import android.view.Gravity
import android.view.LayoutInflater
import android.view.Surface
import android.view.TextureView
import android.view.View
import android.view.ViewGroup
import android.view.WindowInsets
import android.view.WindowInsetsController
import android.view.WindowManager
import android.view.inputmethod.EditorInfo
import android.view.inputmethod.InputMethodManager
import android.widget.CheckBox
import android.widget.EditText
import android.widget.ImageView
import android.widget.LinearLayout
import android.widget.ListView
import android.widget.ProgressBar
import android.widget.ScrollView
import android.widget.TextView
import com.google.zxing.BarcodeFormat
import com.google.zxing.BinaryBitmap
import com.google.zxing.DecodeHintType
import com.google.zxing.MultiFormatReader
import com.google.zxing.PlanarYUVLuminanceSource
import com.google.zxing.common.HybridBinarizer
import okhttp3.Call
import org.json.JSONArray
import org.json.JSONObject
import java.io.File
import java.io.IOException
import java.io.InputStream
import java.io.OutputStream
import kotlin.math.abs
import kotlin.math.roundToInt

class MainActivity : Activity() {

    /**
     * Applies the stored language (system / Arabic / English) before the
     * activity builds its resources, so all layouts and strings use it.
     */
    override fun attachBaseContext(newBase: Context) {
        val saved = newBase.getSharedPreferences(PREFS_NAME, MODE_PRIVATE).getString(KEY_LANG, null)
        super.attachBaseContext(Lang.wrap(newBase, Lang.normalizeMode(saved)))
    }

    // ------------------------------------------------------------ preferences
    private lateinit var prefs: SharedPreferences
    private var api: ApiClient? = null
    private var loggedIn = false
    private var appVisible = false

    // ---------------------------------------------------------------- session
    private var currentTab = TAB_DASHBOARD
    private var polling = false
    private var powerBusy = false

    private var dashboardLoading = false

    private var procSort = "cpu"
    private var procQuery = ""
    private var procLoading = false
    private var procFirstLoad = true
    private var procRequestSeq = 0
    private var processAdapter: ProcessAdapter? = null

    private var disksLoading = false
    private var disksLoadedAt = 0L
    private var disksRequestSeq = 0

    private var remoteSession: RemoteSession? = null
    private var remoteWanted = false
    private var lastRemoteX = 0.5f
    private var lastRemoteY = 0.5f
    private var lastRemoteDims = ""
    private var lastRemoteHintAt = 0L
    // Remote 1.6.0: fullscreen/landscape mode and multi-monitor selection.
    private var remoteFullscreen = false
    private var remoteImmersive = false
    private var remoteMonitors: List<MonitorInfo> = emptyList()
    private var remoteMonitorIndex: Int? = null
    private var remoteMonitorSeq = 0

    // Terminal
    private var termShell = SHELL_POWERSHELL
    private var termPhase = TERM_PHASE_IDLE
    private var termOffset = 0L
    private var termPolling = false
    private var termPollFailures = 0
    private var termGeneration = 0
    private var termAutoScroll = true
    private val termTranscript = SpannableStringBuilder()

    // Tools: Wi-Fi files + clipboard sync
    private var toolsSection = TOOLS_FILES
    private var filesLoading = false
    private var filesRequestSeq = 0
    private var filesMode = FILES_MODE_ROOTS
    private var filesRootsLoaded = false
    private var filesHome = ""
    private var filesRoots: List<FileRoot> = emptyList()
    private var filesCurrentPath: String? = null
    private var filesCurrentParent: String? = null
    private var filesEntries: List<FileEntry> = emptyList()
    private var filesFolderLoaded = false
    private var filesDeleting = false
    private var filesMutating = false
    private var filesOpSeq = 0
    private var filesSort = Sync.SORT_NAME
    private var filesQuery = ""
    private var pendingUploadDir: String? = null
    private var pendingDownload: FileEntry? = null
    private var fileAdapter: FileAdapter? = null
    private var activeTransfer: Transfer? = null
    private var transferSeq = 0
    // Rename / new-folder dialog and image preview state.
    private var nameDialogMode = NAME_DIALOG_NONE
    private var nameDialogEntry: FileEntry? = null
    private var previewCall: Call? = null
    private var previewTemp: File? = null
    private var previewBitmap: Bitmap? = null
    private var previewLoading = false

    private var clipboardLoading = false
    private var clipboardLoadSeq = 0
    private var lastClipboardLoadAt = 0L
    private var clipboardPc: ClipboardState? = null
    private var clipboardPcError: String? = null
    private var clipboardPhoneText: String? = null
    private var clipboardActionSeq = 0
    private var clipboardBusyAction = 0

    // Session / dialog state
    private var sessionHostname = ""
    private var pinVisible = false
    private var confirmAction: (() -> Unit)? = null

    // In-app updater (settings sheet -> relay Worker -> system installer)
    private val appUpdater by lazy { AppUpdater(this) }
    private var updatePermissionPending = false

    private val handler = Handler(Looper.getMainLooper())

    private val hideToastRunnable = Runnable {
        if (::toastPill.isInitialized) toastPill.visibility = View.GONE
    }

    // ------------------------------------------------------------------- views
    private lateinit var root: View
    private lateinit var loginScroll: ScrollView
    private lateinit var loginLang: TextView
    private lateinit var loginUrl: EditText
    private lateinit var loginPin: EditText
    private lateinit var loginPinToggle: ImageView
    private lateinit var loginScanQr: TextView
    private lateinit var loginRemember: CheckBox
    private lateinit var loginError: TextView
    private lateinit var loginBtn: TextView
    private lateinit var loginProgress: ProgressBar
    private lateinit var loginOnlineCode: EditText
    private lateinit var loginOnlineError: TextView
    private lateinit var loginOpenBot: TextView

    private lateinit var mainRoot: View
    private lateinit var mainHeader: View
    private lateinit var bottomNav: View
    private lateinit var topHostname: TextView
    private lateinit var connectionPill: View
    private lateinit var statusDot: View
    private lateinit var statusText: TextView

    // Overlays
    private lateinit var overlayRoot: View
    private lateinit var toastPill: TextView

    private lateinit var settingsOverlay: View
    private lateinit var settingsScrim: View
    private lateinit var settingsSheet: View
    private lateinit var sheetHost: TextView
    private lateinit var sheetAddress: TextView
    private lateinit var sheetVersion: TextView
    private lateinit var sheetLanguageRow: View
    private lateinit var sheetLanguageValue: TextView
    private lateinit var sheetThemeRow: View
    private lateinit var sheetThemeValue: TextView
    private lateinit var sheetUpdateRow: View
    private lateinit var sheetUpdateValue: TextView
    private lateinit var sheetChangeConnection: TextView
    private lateinit var sheetClose: TextView

    private lateinit var languageOverlay: View
    private lateinit var languageScrim: View
    private lateinit var langOptionSystem: View
    private lateinit var langOptionArabic: View
    private lateinit var langOptionEnglish: View
    private lateinit var langCheckSystem: ImageView
    private lateinit var langCheckArabic: ImageView
    private lateinit var langCheckEnglish: ImageView
    private lateinit var langCancel: TextView

    private lateinit var themeOverlay: View
    private lateinit var themeScrim: View
    private lateinit var themeScroll: ScrollView
    private lateinit var themeList: LinearLayout
    private lateinit var themeCancel: TextView

    private lateinit var confirmOverlay: View
    private lateinit var confirmScrim: View
    private lateinit var confirmTitle: TextView
    private lateinit var confirmMessage: TextView
    private lateinit var confirmCancel: TextView
    private lateinit var confirmOk: TextView

    private lateinit var keyboardOverlay: View
    private lateinit var keyboardScrim: View
    private lateinit var keyboardInput: EditText
    private lateinit var kbPaste: ImageView
    private lateinit var kbClose: TextView
    private lateinit var kbSend: TextView

    private lateinit var nameOverlay: View
    private lateinit var nameScrim: View
    private lateinit var nameTitle: TextView
    private lateinit var nameDesc: TextView
    private lateinit var nameInput: EditText
    private lateinit var nameCancel: TextView
    private lateinit var nameConfirm: TextView

    private lateinit var monitorOverlay: View
    private lateinit var monitorScrim: View
    private lateinit var monitorOptions: LinearLayout
    private lateinit var monitorCancel: TextView

    private lateinit var imageOverlay: View
    private lateinit var imageScrim: View
    private lateinit var imageTitle: TextView
    private lateinit var imagePreview: ImageView
    private lateinit var imageClose: TextView

    private lateinit var qrScanOverlay: View
    private lateinit var qrScanPreview: TextureView
    private lateinit var qrScanHint: TextView
    private lateinit var qrScanClose: TextView

    // Local-connect QR scanner (Camera2 preview + ZXing decode on a worker).
    @Volatile private var qrCameraActive = false
    @Volatile private var qrDecodePaused = false
    private var qrPendingPermission = false
    @Volatile private var qrCameraDevice: CameraDevice? = null
    @Volatile private var qrCaptureSession: CameraCaptureSession? = null
    @Volatile private var qrImageReader: ImageReader? = null
    @Volatile private var qrPreviewSurface: Surface? = null
    @Volatile private var qrThread: HandlerThread? = null
    @Volatile private var qrHandler: Handler? = null
    @Volatile private var qrCharacteristics: CameraCharacteristics? = null
    @Volatile private var qrPreviewSize: Size? = null
    @Volatile private var qrLuma: ByteArray? = null
    @Volatile private var qrLastDecodeAt = 0L
    private val qrHints: Map<DecodeHintType, Any> = mapOf(
        DecodeHintType.TRY_HARDER to true,
        DecodeHintType.POSSIBLE_FORMATS to listOf(BarcodeFormat.QR_CODE)
    )
    private val qrSurfaceListener = object : TextureView.SurfaceTextureListener {
        override fun onSurfaceTextureAvailable(surface: SurfaceTexture, width: Int, height: Int) {
            if (::qrScanOverlay.isInitialized && qrScanOverlay.visibility == View.VISIBLE) {
                startQrCamera()
            }
        }

        override fun onSurfaceTextureSizeChanged(surface: SurfaceTexture, width: Int, height: Int) {
            applyQrPreviewTransform()
        }

        override fun onSurfaceTextureDestroyed(surface: SurfaceTexture): Boolean {
            stopQrCamera()
            return true
        }

        override fun onSurfaceTextureUpdated(surface: SurfaceTexture) {}
    }

    private lateinit var dashboardView: View
    private lateinit var dashHostname: TextView
    private lateinit var dashOs: TextView
    private lateinit var dashUptime: TextView
    private lateinit var dashBattery: TextView
    private lateinit var dashBatteryChip: TextView
    private lateinit var dashUser: TextView
    private lateinit var dashCpuModel: TextView
    private lateinit var dashCpu: TextView
    private lateinit var dashCpuBar: ProgressBar
    private lateinit var dashCpuSub: TextView
    private lateinit var dashCpuTempChip: View
    private lateinit var dashCpuTempIcon: ImageView
    private lateinit var dashCpuTemp: TextView
    private lateinit var dashGpuCard: View
    private lateinit var dashGpuName: TextView
    private lateinit var dashGpu: TextView
    private lateinit var dashGpuBar: ProgressBar
    private lateinit var dashGpuSub: TextView
    private lateinit var dashGpuTempChip: View
    private lateinit var dashGpuTempIcon: ImageView
    private lateinit var dashGpuTemp: TextView
    private lateinit var dashRam: TextView
    private lateinit var dashRamBar: ProgressBar
    private lateinit var dashRamSub: TextView
    private var dashCpuEq: ProgressBar? = null
    private var dashGpuEq: ProgressBar? = null

    private lateinit var processesView: View
    private lateinit var procSearch: EditText
    private lateinit var procSortCpu: TextView
    private lateinit var procSortMemory: TextView
    private lateinit var procSortName: TextView
    private lateinit var procCount: TextView
    private lateinit var procList: ListView
    private lateinit var procEmpty: View
    private lateinit var procEmptyText: TextView
    private lateinit var procLoadingView: ProgressBar

    private lateinit var disksView: View
    private lateinit var disksTitle: TextView
    private lateinit var disksSummary: TextView
    private lateinit var disksContainer: LinearLayout
    private lateinit var disksEmpty: View
    private lateinit var disksEmptyText: TextView

    private lateinit var remoteView: View
    private lateinit var remoteContent: LinearLayout
    private lateinit var remoteScreenCard: View
    private lateinit var remoteScreenHolder: View
    private lateinit var remoteHeader: View
    private lateinit var remoteHint: View
    private lateinit var remoteTextRow: View
    private lateinit var remoteQuickCard: View
    private lateinit var remoteShortcutsCard: View
    private lateinit var remoteNote: View
    private lateinit var remoteStatus: TextView
    private lateinit var remoteLiveDot: View
    private lateinit var remoteFrameInfo: TextView
    private lateinit var remoteMonitor: TextView
    private lateinit var remoteFullscreenBtn: ImageView
    private lateinit var remoteExitFullscreen: ImageView
    private lateinit var remoteScreen: RemoteScreenView
    private lateinit var remoteTextInput: EditText
    private lateinit var remotePaste: ImageView
    private lateinit var remoteSendText: TextView

    private lateinit var toolsView: View
    private lateinit var toolsTabFiles: View
    private lateinit var toolsTabFilesIcon: ImageView
    private lateinit var toolsTabFilesLabel: TextView
    private lateinit var toolsTabClipboard: View
    private lateinit var toolsTabClipboardIcon: ImageView
    private lateinit var toolsTabClipboardLabel: TextView

    private lateinit var filesView: View
    private lateinit var filesUp: ImageView
    private lateinit var filesPath: TextView
    private lateinit var filesRefresh: ImageView
    private lateinit var filesSummary: TextView
    private lateinit var filesThisPc: TextView
    private lateinit var filesUploadBtn: View
    private lateinit var filesUploadLabel: TextView
    private lateinit var filesSearchRow: View
    private lateinit var filesSearch: EditText
    private lateinit var filesToolbar: View
    private lateinit var filesSortName: TextView
    private lateinit var filesSortSize: TextView
    private lateinit var filesSortDate: TextView
    private lateinit var filesNewFolder: TextView
    private lateinit var filesTransferCard: View
    private lateinit var filesTransferTitle: TextView
    private lateinit var filesTransferCancel: TextView
    private lateinit var filesTransferBar: ProgressBar
    private lateinit var filesTransferInfo: TextView
    private lateinit var filesList: ListView
    private lateinit var filesRootsScroll: ScrollView
    private lateinit var filesRootsContainer: LinearLayout
    private lateinit var filesEmpty: TextView
    private lateinit var filesLoadingView: ProgressBar

    private lateinit var clipboardView: View
    private lateinit var clipboardPcRefresh: TextView
    private lateinit var clipboardPcPreview: TextView
    private lateinit var clipboardPcMeta: TextView
    private lateinit var clipboardPcCopy: TextView
    private lateinit var clipboardPcPaste: TextView
    private lateinit var clipboardPhoneRefresh: TextView
    private lateinit var clipboardPhonePreview: TextView
    private lateinit var clipboardPhoneMeta: TextView
    private lateinit var clipboardPhoneSend: TextView

    /** One upload or download that is currently running. */
    private class Transfer(
        val id: Int,
        val upload: Boolean,
        val name: String,
        val uri: Uri
    ) {
        @Volatile var call: Call? = null
        @Volatile var total = -1L
    }

    private lateinit var terminalView: View
    private lateinit var termShellPowerShell: TextView
    private lateinit var termShellCmd: TextView
    private lateinit var termClear: TextView
    private lateinit var termStop: TextView
    private lateinit var termStatus: TextView
    private lateinit var termSaved: TextView
    private lateinit var termScroll: ScrollView
    private lateinit var termOutput: TextView
    private lateinit var termInput: EditText
    private lateinit var termSend: TextView

    // ---------------------------------------------------------------- runnables
    private val pollRunnable = object : Runnable {
        override fun run() {
            if (!polling || !loggedIn || !appVisible) return
            when (currentTab) {
                TAB_DASHBOARD -> loadSystem()
                TAB_PROCESSES -> loadProcesses(force = false)
                TAB_DISKS -> if (SystemClock.elapsedRealtime() - disksLoadedAt >= DISKS_INTERVAL_MS) {
                    loadDisks()
                }
                // Clipboard section: silently poll the PC clipboard so text
                // copied on the PC shows up on the phone without tapping Refresh.
                TAB_TOOLS -> if (toolsSection == TOOLS_CLIPBOARD &&
                    SystemClock.elapsedRealtime() - lastClipboardLoadAt >= CLIPBOARD_POLL_MS
                ) {
                    loadPcClipboard(silent = true)
                }
            }
            handler.postDelayed(this, POLL_INTERVAL_MS)
        }
    }

    private val searchDebounce = Runnable {
        if (loggedIn && appVisible && currentTab == TAB_PROCESSES) {
            procQuery = procSearch.text.toString().trim()
            loadProcesses(force = true)
        }
    }

    private val remoteRetryRunnable = Runnable {
        if (remoteWanted && loggedIn && appVisible && currentTab == TAB_REMOTE) {
            startRemote()
        }
    }

    private val termPollRunnable = Runnable { termPollTick() }

    // ---------------------------------------------------------------- lifecycle
    override fun onCreate(savedInstanceState: Bundle?) {
        // SharedPreferences first: the theme style has to be applied before the
        // window and layout are created, and the language (attachBaseContext)
        // is already wrapped by the time we get here.
        prefs = getSharedPreferences(PREFS_NAME, MODE_PRIVATE)
        setTheme(Themes.entry(Themes.current(prefs)).styleRes)
        super.onCreate(savedInstanceState)
        setContentView(R.layout.activity_main)
        bindViews()
        setupEdgeToEdge()
        setupListeners()
        setupBackHandling()
        appUpdater.onStateChanged = { state -> renderUpdateState(state) }
        renderUpdateState(appUpdater.state)

        val token = prefs.getString(KEY_TOKEN, null)
        val baseUrl = prefs.getString(KEY_URL, null)
        if (!token.isNullOrBlank() && !baseUrl.isNullOrBlank()) {
            api = ApiClient(baseUrl, token)
            loggedIn = true
            showMain()
        } else {
            loggedIn = false
            showLogin(prefs.getString(KEY_URL, "").orEmpty(), null)
        }
    }

    override fun onStart() {
        super.onStart()
        appVisible = true
        if (loggedIn) startPolling()
        // Returning from the "install unknown apps" settings page: if the
        // permission was granted, continue straight into the installer.
        if (updatePermissionPending) {
            updatePermissionPending = false
            if (appUpdater.canInstallNow() && appUpdater.state is AppUpdater.State.Ready) {
                if (appUpdater.installReady(this) == AppUpdater.InstallResult.NEEDS_PERMISSION) {
                    updatePermissionPending = true
                }
            }
            renderUpdateState(appUpdater.state)
        }
        // Coming back from the background: the phone clipboard may have changed
        // (and Android only lets us read it while the app is in front).
        if (loggedIn && currentTab == TAB_TOOLS && toolsSection == TOOLS_CLIPBOARD) {
            refreshPhoneClipboard()
            loadPcClipboard(silent = true)
        }
        // Re-apply immersive / keep-screen-on when coming back on the Remote tab.
        applyRemoteMode()
    }

    override fun onStop() {
        appVisible = false
        stopPolling()
        stopRemote()
        // Never keep the phone in forced landscape immersive mode in the background.
        remoteFullscreen = false
        requestedOrientation = ActivityInfo.SCREEN_ORIENTATION_UNSPECIFIED
        applyRemoteMode()
        closePreview()
        closeQrScan()
        hideNameDialog()
        handler.removeCallbacks(searchDebounce)
        handler.removeCallbacks(termPollRunnable)
        // Drop in-flight clipboard responses; running file transfers keep
        // going in the background and report back if the activity survives.
        cancelPendingClipboardWork()
        super.onStop()
    }

    /**
     * Rotation is handled in place (the manifest lists configChanges) so the
     * screen stream keeps running when the phone turns to landscape.
     */
    override fun onConfigurationChanged(newConfig: Configuration) {
        super.onConfigurationChanged(newConfig)
        applyRemoteMode()
    }

    /**
     * Back on any tab other than the dashboard returns to the dashboard;
     * on the dashboard (or login) it behaves like a normal back press.
     * API 33+ uses OnBackInvokedCallback (predictive back, required for
     * apps targeting Android 16); older releases use onBackPressed().
     */
    private fun setupBackHandling() {
        if (Build.VERSION.SDK_INT >= 33) {
            onBackInvokedDispatcher.registerOnBackInvokedCallback(
                android.window.OnBackInvokedDispatcher.PRIORITY_DEFAULT
            ) {
                if (!dismissTopOverlay()) {
                    if (loggedIn && currentTab == TAB_REMOTE && isRemoteFullscreenActive()) {
                        exitRemoteFullscreen()
                        return@registerOnBackInvokedCallback
                    }
                    if (loggedIn && handleToolsBack()) return@registerOnBackInvokedCallback
                    if (loggedIn && currentTab != TAB_DASHBOARD) {
                        selectTab(TAB_DASHBOARD, refresh = false)
                    } else {
                        finish()
                    }
                }
            }
        }
    }

    @Deprecated("Deprecated in Java")
    @Suppress("DEPRECATION")
    override fun onBackPressed() {
        if (Build.VERSION.SDK_INT >= 33) return
        if (dismissTopOverlay()) return
        if (loggedIn && currentTab == TAB_REMOTE && isRemoteFullscreenActive()) {
            exitRemoteFullscreen()
            return
        }
        if (loggedIn && handleToolsBack()) return
        if (loggedIn && currentTab != TAB_DASHBOARD) {
            selectTab(TAB_DASHBOARD, refresh = false)
            return
        }
        super.onBackPressed()
    }

    override fun onDestroy() {
        activeTransfer?.call?.cancel()
        remoteSession?.close()
        remoteSession = null
        closePreview()
        stopQrCamera()
        handler.removeCallbacksAndMessages(null)
        appUpdater.cancel()
        super.onDestroy()
    }

    // ------------------------------------------------------------------ binding
    private fun bindViews() {
        root = findViewById(R.id.root)
        // Every theme ships its own dashboard layout; inflate the active one into
        // the shared content frame before looking up the dashboard views.
        val content = findViewById<ViewGroup>(R.id.contentContainer)
        content.addView(layoutInflater.inflate(Themes.dashboardLayout(Themes.current(prefs)), content, false), 0)
        loginScroll = findViewById(R.id.loginScroll)
        loginLang = findViewById(R.id.loginLang)
        loginUrl = findViewById(R.id.loginUrl)
        loginPin = findViewById(R.id.loginPin)
        loginPinToggle = findViewById(R.id.loginPinToggle)
        loginScanQr = findViewById(R.id.loginScanQr)
        loginRemember = findViewById(R.id.loginRemember)
        loginError = findViewById(R.id.loginError)
        loginBtn = findViewById(R.id.loginBtn)
        loginProgress = findViewById(R.id.loginProgress)
        loginOnlineCode = findViewById(R.id.loginOnlineCode)
        loginOnlineError = findViewById(R.id.loginOnlineError)
        loginOpenBot = findViewById(R.id.loginOpenBot)

        mainRoot = findViewById(R.id.mainRoot)
        mainHeader = findViewById(R.id.mainHeader)
        bottomNav = findViewById(R.id.bottomNav)
        topHostname = findViewById(R.id.topHostname)
        connectionPill = findViewById(R.id.connectionPill)
        statusDot = findViewById(R.id.statusDot)
        statusText = findViewById(R.id.statusText)

        overlayRoot = findViewById(R.id.overlayRoot)
        toastPill = findViewById(R.id.toastPill)

        settingsOverlay = findViewById(R.id.settingsOverlay)
        settingsScrim = findViewById(R.id.settingsScrim)
        settingsSheet = findViewById(R.id.settingsSheet)
        sheetHost = findViewById(R.id.sheetHost)
        sheetAddress = findViewById(R.id.sheetAddress)
        sheetVersion = findViewById(R.id.sheetVersion)
        sheetLanguageRow = findViewById(R.id.sheetLanguageRow)
        sheetLanguageValue = findViewById(R.id.sheetLanguageValue)
        sheetThemeRow = findViewById(R.id.sheetThemeRow)
        sheetThemeValue = findViewById(R.id.sheetThemeValue)
        sheetUpdateRow = findViewById(R.id.sheetUpdateRow)
        sheetUpdateValue = findViewById(R.id.sheetUpdateValue)
        sheetChangeConnection = findViewById(R.id.sheetChangeConnection)
        sheetClose = findViewById(R.id.sheetClose)

        languageOverlay = findViewById(R.id.languageOverlay)
        languageScrim = findViewById(R.id.languageScrim)
        langOptionSystem = findViewById(R.id.langOptionSystem)
        langOptionArabic = findViewById(R.id.langOptionArabic)
        langOptionEnglish = findViewById(R.id.langOptionEnglish)
        langCheckSystem = findViewById(R.id.langCheckSystem)
        langCheckArabic = findViewById(R.id.langCheckArabic)
        langCheckEnglish = findViewById(R.id.langCheckEnglish)
        langCancel = findViewById(R.id.langCancel)

        themeOverlay = findViewById(R.id.themeOverlay)
        themeScrim = findViewById(R.id.themeScrim)
        themeScroll = findViewById(R.id.themeScroll)
        themeList = findViewById(R.id.themeList)
        themeCancel = findViewById(R.id.themeCancel)

        confirmOverlay = findViewById(R.id.confirmOverlay)
        confirmScrim = findViewById(R.id.confirmScrim)
        confirmTitle = findViewById(R.id.confirmTitle)
        confirmMessage = findViewById(R.id.confirmMessage)
        confirmCancel = findViewById(R.id.confirmCancel)
        confirmOk = findViewById(R.id.confirmOk)

        keyboardOverlay = findViewById(R.id.keyboardOverlay)
        keyboardScrim = findViewById(R.id.keyboardScrim)
        keyboardInput = findViewById(R.id.keyboardInput)
        kbPaste = findViewById(R.id.kbPaste)
        kbClose = findViewById(R.id.kbClose)
        kbSend = findViewById(R.id.kbSend)

        nameOverlay = findViewById(R.id.nameOverlay)
        nameScrim = findViewById(R.id.nameScrim)
        nameTitle = findViewById(R.id.nameTitle)
        nameDesc = findViewById(R.id.nameDesc)
        nameInput = findViewById(R.id.nameInput)
        nameCancel = findViewById(R.id.nameCancel)
        nameConfirm = findViewById(R.id.nameConfirm)

        monitorOverlay = findViewById(R.id.monitorOverlay)
        monitorScrim = findViewById(R.id.monitorScrim)
        monitorOptions = findViewById(R.id.monitorOptions)
        monitorCancel = findViewById(R.id.monitorCancel)

        imageOverlay = findViewById(R.id.imageOverlay)
        imageScrim = findViewById(R.id.imageScrim)
        imageTitle = findViewById(R.id.imageTitle)
        imagePreview = findViewById(R.id.imagePreview)
        imageClose = findViewById(R.id.imageClose)

        qrScanOverlay = findViewById(R.id.qrScanOverlay)
        qrScanPreview = findViewById(R.id.qrScanPreview)
        qrScanHint = findViewById(R.id.qrScanHint)
        qrScanClose = findViewById(R.id.qrScanClose)
        qrScanPreview.surfaceTextureListener = qrSurfaceListener

        dashboardView = findViewById(R.id.dashboardView)
        dashHostname = findViewById(R.id.dashHostname)
        dashOs = findViewById(R.id.dashOs)
        dashBatteryChip = findViewById(R.id.dashBatteryChip)
        dashUptime = findViewById(R.id.dashUptime)
        dashBattery = findViewById(R.id.dashBattery)
        dashUser = findViewById(R.id.dashUser)
        dashCpuModel = findViewById(R.id.dashCpuModel)
        dashCpu = findViewById(R.id.dashCpu)
        dashCpuBar = findViewById(R.id.dashCpuBar)
        dashCpuSub = findViewById(R.id.dashCpuSub)
        dashCpuTempChip = findViewById(R.id.dashCpuTempChip)
        dashCpuTempIcon = findViewById(R.id.dashCpuTempIcon)
        dashCpuTemp = findViewById(R.id.dashCpuTemp)
        dashGpuCard = findViewById(R.id.dashGpuCard)
        dashGpuName = findViewById(R.id.dashGpuName)
        dashGpu = findViewById(R.id.dashGpu)
        dashGpuBar = findViewById(R.id.dashGpuBar)
        dashGpuSub = findViewById(R.id.dashGpuSub)
        dashGpuTempChip = findViewById(R.id.dashGpuTempChip)
        dashGpuTempIcon = findViewById(R.id.dashGpuTempIcon)
        dashGpuTemp = findViewById(R.id.dashGpuTemp)
        dashRam = findViewById(R.id.dashRam)
        dashRamBar = findViewById(R.id.dashRamBar)
        dashRamSub = findViewById(R.id.dashRamSub)
        dashCpuEq = findViewById(R.id.dashCpuEq)
        dashGpuEq = findViewById(R.id.dashGpuEq)

        processesView = findViewById(R.id.processesView)
        procSearch = findViewById(R.id.procSearch)
        procSortCpu = findViewById(R.id.procSortCpu)
        procSortMemory = findViewById(R.id.procSortMemory)
        procSortName = findViewById(R.id.procSortName)
        procCount = findViewById(R.id.procCount)
        procList = findViewById(R.id.procList)
        procEmpty = findViewById(R.id.procEmpty)
        procEmptyText = findViewById(R.id.procEmptyText)
        procLoadingView = findViewById(R.id.procLoading)

        disksView = findViewById(R.id.disksView)
        disksTitle = findViewById(R.id.disksTitle)
        disksSummary = findViewById(R.id.disksSummary)
        disksContainer = findViewById(R.id.disksContainer)
        disksEmpty = findViewById(R.id.disksEmpty)
        disksEmptyText = findViewById(R.id.disksEmptyText)

        remoteView = findViewById(R.id.remoteView)
        remoteContent = findViewById(R.id.remoteContent)
        remoteView.addOnLayoutChangeListener { _, _, _, _, _, _, _, _, _ ->
            if (!isRemoteFullscreenActive() || remoteView.height <= 0) return@addOnLayoutChangeListener
            val params = remoteContent.layoutParams
            if (params != null && params.height != remoteView.height) {
                params.height = remoteView.height
                remoteContent.layoutParams = params
            }
        }
        remoteScreenCard = findViewById(R.id.remoteScreenCard)
        remoteScreenHolder = findViewById(R.id.remoteScreenHolder)
        remoteHeader = findViewById(R.id.remoteHeader)
        remoteHint = findViewById(R.id.remoteHint)
        remoteTextRow = findViewById(R.id.remoteTextRow)
        remoteQuickCard = findViewById(R.id.remoteQuickCard)
        remoteShortcutsCard = findViewById(R.id.remoteShortcutsCard)
        remoteNote = findViewById(R.id.remoteNote)
        remoteStatus = findViewById(R.id.remoteStatus)
        remoteLiveDot = findViewById(R.id.remoteLiveDot)
        remoteFrameInfo = findViewById(R.id.remoteFrameInfo)
        remoteMonitor = findViewById(R.id.remoteMonitor)
        remoteFullscreenBtn = findViewById(R.id.remoteFullscreen)
        remoteExitFullscreen = findViewById(R.id.remoteExitFullscreen)
        remoteScreen = findViewById(R.id.remoteScreen)
        remoteTextInput = findViewById(R.id.remoteTextInput)
        remotePaste = findViewById(R.id.remotePaste)
        remoteSendText = findViewById(R.id.remoteSendText)

        toolsView = findViewById(R.id.toolsView)
        toolsTabFiles = findViewById(R.id.toolsTabFiles)
        toolsTabFilesIcon = findViewById(R.id.toolsTabFilesIcon)
        toolsTabFilesLabel = findViewById(R.id.toolsTabFilesLabel)
        toolsTabClipboard = findViewById(R.id.toolsTabClipboard)
        toolsTabClipboardIcon = findViewById(R.id.toolsTabClipboardIcon)
        toolsTabClipboardLabel = findViewById(R.id.toolsTabClipboardLabel)

        filesView = findViewById(R.id.filesView)
        filesUp = findViewById(R.id.filesUp)
        filesPath = findViewById(R.id.filesPath)
        filesRefresh = findViewById(R.id.filesRefresh)
        filesSummary = findViewById(R.id.filesSummary)
        filesThisPc = findViewById(R.id.filesThisPc)
        filesUploadBtn = findViewById(R.id.filesUploadBtn)
        filesUploadLabel = findViewById(R.id.filesUploadLabel)
        filesSearchRow = findViewById(R.id.filesSearchRow)
        filesSearch = findViewById(R.id.filesSearch)
        filesToolbar = findViewById(R.id.filesToolbar)
        filesSortName = findViewById(R.id.filesSortName)
        filesSortSize = findViewById(R.id.filesSortSize)
        filesSortDate = findViewById(R.id.filesSortDate)
        filesNewFolder = findViewById(R.id.filesNewFolder)
        filesTransferCard = findViewById(R.id.filesTransferCard)
        filesTransferTitle = findViewById(R.id.filesTransferTitle)
        filesTransferCancel = findViewById(R.id.filesTransferCancel)
        filesTransferBar = findViewById(R.id.filesTransferBar)
        filesTransferInfo = findViewById(R.id.filesTransferInfo)
        filesList = findViewById(R.id.filesList)
        filesRootsScroll = findViewById(R.id.filesRootsScroll)
        filesRootsContainer = findViewById(R.id.filesRootsContainer)
        filesEmpty = findViewById(R.id.filesEmpty)
        filesLoadingView = findViewById(R.id.filesLoading)

        clipboardView = findViewById(R.id.clipboardView)
        clipboardPcRefresh = findViewById(R.id.clipboardPcRefresh)
        clipboardPcPreview = findViewById(R.id.clipboardPcPreview)
        clipboardPcMeta = findViewById(R.id.clipboardPcMeta)
        clipboardPcCopy = findViewById(R.id.clipboardPcCopy)
        clipboardPcPaste = findViewById(R.id.clipboardPcPaste)
        clipboardPhoneRefresh = findViewById(R.id.clipboardPhoneRefresh)
        clipboardPhonePreview = findViewById(R.id.clipboardPhonePreview)
        clipboardPhoneMeta = findViewById(R.id.clipboardPhoneMeta)
        clipboardPhoneSend = findViewById(R.id.clipboardPhoneSend)

        terminalView = findViewById(R.id.terminalView)
        termShellPowerShell = findViewById(R.id.termShellPowerShell)
        termShellCmd = findViewById(R.id.termShellCmd)
        termClear = findViewById(R.id.termClear)
        termStop = findViewById(R.id.termStop)
        termStatus = findViewById(R.id.termStatus)
        termSaved = findViewById(R.id.termSaved)
        termScroll = findViewById(R.id.termScroll)
        termOutput = findViewById(R.id.termOutput)
        termInput = findViewById(R.id.termInput)
        termSend = findViewById(R.id.termSend)
        termShell = normalizeTermShell(prefs.getString(KEY_TERM_SHELL, null))
        termOutput.setText(termTranscript, TextView.BufferType.SPANNABLE)
        termScroll.setOnScrollChangeListener { _, _, _, _, _ ->
            val child = termScroll.getChildAt(0) ?: return@setOnScrollChangeListener
            termAutoScroll = termScroll.scrollY + termScroll.height >= child.height - dp(36)
        }

        processAdapter = ProcessAdapter { process -> confirmKill(process) }
        procList.adapter = processAdapter

        fileAdapter = FileAdapter(
            onClick = { entry ->
                when {
                    entry.isDir -> openFolder(entry.path)
                    Sync.isImageFile(entry.name) -> previewImage(entry)
                }
            },
            onDownload = { entry -> requestDownload(entry) },
            onDelete = { entry -> confirmDelete(entry) },
            onRename = { entry -> showRenameDialog(entry) }
        )
        filesList.adapter = fileAdapter
    }

    private fun setupEdgeToEdge() {
        window.statusBarColor = Color.TRANSPARENT
        window.navigationBarColor = Color.TRANSPARENT
        // Light themes (Windows 95) need dark status/navigation icons.
        val lightBars = Themes.isLight(this)
        val lightBarsMask = WindowInsetsController.APPEARANCE_LIGHT_STATUS_BARS or
            WindowInsetsController.APPEARANCE_LIGHT_NAVIGATION_BARS
        if (Build.VERSION.SDK_INT >= 30) {
            window.setDecorFitsSystemWindows(false)
            window.setNavigationBarContrastEnforced(false)
            window.insetsController?.setSystemBarsAppearance(
                if (lightBars) lightBarsMask else 0,
                lightBarsMask
            )
        } else {
            @Suppress("DEPRECATION")
            window.decorView.systemUiVisibility =
                (if (lightBars) {
                    View.SYSTEM_UI_FLAG_LIGHT_STATUS_BAR or View.SYSTEM_UI_FLAG_LIGHT_NAVIGATION_BAR
                } else {
                    0
                }) or
                View.SYSTEM_UI_FLAG_LAYOUT_STABLE or
                View.SYSTEM_UI_FLAG_LAYOUT_FULLSCREEN or
                View.SYSTEM_UI_FLAG_LAYOUT_HIDE_NAVIGATION
        }

        root.setOnApplyWindowInsetsListener { view, insets ->
            if (Build.VERSION.SDK_INT >= 30) {
                val bars = insets.getInsets(WindowInsets.Type.systemBars() or WindowInsets.Type.ime())
                view.setPadding(bars.left, bars.top, bars.right, bars.bottom)
            } else {
                @Suppress("DEPRECATION")
                view.setPadding(
                    insets.systemWindowInsetLeft,
                    insets.systemWindowInsetTop,
                    insets.systemWindowInsetRight,
                    insets.systemWindowInsetBottom
                )
            }
            insets
        }
    }

    private fun setupListeners() {
        loginLang.setOnClickListener { toggleLanguage() }
        loginBtn.setOnClickListener { attemptLogin() }
        loginScanQr.setOnClickListener { openQrScan() }
        qrScanClose.setOnClickListener { closeQrScan() }
        loginPinToggle.setOnClickListener {
            pinVisible = !pinVisible
            applyPinVisibility()
        }
        loginRemember.setOnCheckedChangeListener { _, checked ->
            prefs.edit().putBoolean(KEY_REMEMBER, checked).apply()
        }
        loginPin.setOnEditorActionListener { _, actionId, _ ->
            if (actionId == EditorInfo.IME_ACTION_DONE) {
                attemptLogin()
                true
            } else {
                false
            }
        }
        loginUrl.setOnEditorActionListener { _, actionId, _ ->
            if (actionId == EditorInfo.IME_ACTION_NEXT) {
                loginPin.requestFocus()
                true
            } else {
                false
            }
        }
        loginOpenBot.setOnClickListener { openTelegramBot() }
        loginOnlineCode.setOnEditorActionListener { _, actionId, _ ->
            if (actionId == EditorInfo.IME_ACTION_GO || actionId == EditorInfo.IME_ACTION_DONE) {
                openTelegramBot()
                true
            } else {
                false
            }
        }

        connectionPill.setOnClickListener {
            if (loggedIn && currentTab != TAB_REMOTE) refreshCurrentTab(force = true)
        }
        findViewById<View>(R.id.settingsBtn).setOnClickListener { showSettingsDialog() }

        // Settings sheet
        settingsScrim.setOnClickListener { hideSettings() }
        sheetClose.setOnClickListener { hideSettings() }
        sheetLanguageRow.setOnClickListener { showLanguageDialog() }
        sheetThemeRow.setOnClickListener { showThemeDialog() }
        sheetUpdateRow.setOnClickListener { onUpdateRowClick() }
        sheetChangeConnection.setOnClickListener {
            hideSettings()
            logoutToLogin(null)
        }

        // Language chooser
        languageScrim.setOnClickListener { hideLanguageDialog() }
        langCancel.setOnClickListener { hideLanguageDialog() }
        langOptionSystem.setOnClickListener {
            hideLanguageDialog()
            setLanguageMode(Lang.MODE_SYSTEM)
        }
        langOptionArabic.setOnClickListener {
            hideLanguageDialog()
            setLanguageMode(Lang.MODE_ARABIC)
        }
        langOptionEnglish.setOnClickListener {
            hideLanguageDialog()
            setLanguageMode(Lang.MODE_ENGLISH)
        }

        // Theme chooser
        themeScrim.setOnClickListener { hideThemeDialog() }
        themeCancel.setOnClickListener { hideThemeDialog() }

        // Confirmation modal
        confirmCancel.setOnClickListener { hideConfirm() }
        confirmScrim.setOnClickListener { hideConfirm() }
        confirmOk.setOnClickListener {
            val action = confirmAction
            hideConfirm()
            action?.invoke()
        }

        // Keyboard / send-text modal
        keyboardScrim.setOnClickListener { hideKeyboardDialog() }
        kbClose.setOnClickListener { hideKeyboardDialog() }
        kbSend.setOnClickListener { submitKeyboardDialog() }
        kbPaste.setOnClickListener { pastePhoneClipboardIntoKeyboard() }
        keyboardInput.setOnEditorActionListener { _, actionId, _ ->
            if (actionId == EditorInfo.IME_ACTION_SEND || actionId == EditorInfo.IME_ACTION_DONE) {
                submitKeyboardDialog()
                true
            } else {
                false
            }
        }

        // Rename / new-folder modal
        nameScrim.setOnClickListener { hideNameDialog() }
        nameCancel.setOnClickListener { hideNameDialog() }
        nameConfirm.setOnClickListener { submitNameDialog() }
        nameInput.setOnEditorActionListener { _, actionId, _ ->
            if (actionId == EditorInfo.IME_ACTION_DONE || actionId == EditorInfo.IME_ACTION_GO) {
                submitNameDialog()
                true
            } else {
                false
            }
        }

        // Monitor picker modal
        monitorScrim.setOnClickListener { hideMonitorDialog() }
        monitorCancel.setOnClickListener { hideMonitorDialog() }

        // Image preview modal
        imageScrim.setOnClickListener { closePreview() }
        imageClose.setOnClickListener { closePreview() }

        findViewById<View>(R.id.btnShutdown).setOnClickListener { confirmPower(ACTION_SHUTDOWN) }
        findViewById<View>(R.id.btnRestart).setOnClickListener { confirmPower(ACTION_RESTART) }
        findViewById<View>(R.id.btnLock).setOnClickListener { confirmPower(ACTION_LOCK) }
        findViewById<View>(R.id.btnCancelShutdown).setOnClickListener { confirmPower(ACTION_CANCEL) }

        findViewById<View>(R.id.tabDashboard).setOnClickListener { selectTab(TAB_DASHBOARD, refresh = false) }
        findViewById<View>(R.id.tabProcesses).setOnClickListener { selectTab(TAB_PROCESSES, refresh = false) }
        findViewById<View>(R.id.tabDisks).setOnClickListener { selectTab(TAB_DISKS, refresh = false) }
        findViewById<View>(R.id.tabRemote).setOnClickListener { selectTab(TAB_REMOTE, refresh = false) }
        findViewById<View>(R.id.tabTerminal).setOnClickListener { selectTab(TAB_TERMINAL, refresh = false) }
        findViewById<View>(R.id.tabTools).setOnClickListener { selectTab(TAB_TOOLS, refresh = false) }

        // Tools: Wi-Fi files + clipboard sync
        toolsTabFiles.setOnClickListener { setToolsSection(TOOLS_FILES) }
        toolsTabClipboard.setOnClickListener { setToolsSection(TOOLS_CLIPBOARD) }
        filesUp.setOnClickListener { goUpFolder() }
        filesRefresh.setOnClickListener { refreshFiles() }
        filesThisPc.setOnClickListener { showRoots() }
        filesUploadBtn.setOnClickListener { pickUploadFile() }
        filesTransferCancel.setOnClickListener { cancelActiveTransfer(showToast = true) }
        filesSearch.addTextChangedListener(object : TextWatcher {
            override fun beforeTextChanged(s: CharSequence?, start: Int, count: Int, after: Int) = Unit
            override fun onTextChanged(s: CharSequence?, start: Int, before: Int, count: Int) = Unit
            override fun afterTextChanged(s: Editable?) {
                filesQuery = s?.toString().orEmpty()
                applyFilesView()
            }
        })
        filesSortName.setOnClickListener { setFilesSort(Sync.SORT_NAME) }
        filesSortSize.setOnClickListener { setFilesSort(Sync.SORT_SIZE) }
        filesSortDate.setOnClickListener { setFilesSort(Sync.SORT_DATE) }
        filesNewFolder.setOnClickListener { showNewFolderDialog() }
        clipboardPcRefresh.setOnClickListener {
            loadPcClipboard(silent = false)
            refreshPhoneClipboard()
        }
        clipboardPhoneRefresh.setOnClickListener { refreshPhoneClipboard() }
        clipboardPcCopy.setOnClickListener { copyPcClipboardToPhone() }
        clipboardPcPaste.setOnClickListener { pastePcClipboardOnPc() }
        clipboardPhoneSend.setOnClickListener { sendPhoneClipboardToPc() }
        remotePaste.setOnClickListener { quickPastePhoneToPc() }

        // Terminal
        termShellPowerShell.setOnClickListener { setTermShell(SHELL_POWERSHELL) }
        termShellCmd.setOnClickListener { setTermShell(SHELL_CMD) }
        termClear.setOnClickListener { termClearTranscript() }
        termStop.setOnClickListener { termCancel() }
        termSend.setOnClickListener { termOnSendButton() }
        termInput.setOnEditorActionListener { _, actionId, _ ->
            when (actionId) {
                EditorInfo.IME_ACTION_SEND, EditorInfo.IME_ACTION_DONE, EditorInfo.IME_ACTION_GO -> {
                    if (termPhase == TERM_PHASE_IDLE) {
                        termStartCommand()
                    } else {
                        toast(getString(R.string.term_busy))
                    }
                    true
                }
                else -> false
            }
        }

        // Processes
        procSortCpu.setOnClickListener { setProcSort("cpu") }
        procSortMemory.setOnClickListener { setProcSort("memory") }
        procSortName.setOnClickListener { setProcSort("name") }
        procSearch.addTextChangedListener(object : TextWatcher {
            override fun beforeTextChanged(s: CharSequence?, start: Int, count: Int, after: Int) = Unit
            override fun onTextChanged(s: CharSequence?, start: Int, before: Int, count: Int) = Unit
            override fun afterTextChanged(s: Editable?) {
                handler.removeCallbacks(searchDebounce)
                handler.postDelayed(searchDebounce, 280L)
            }
        })

        // Remote gestures
        remoteScreen.listener = object : RemoteScreenView.Listener {
            override fun onTap(x: Float, y: Float) = clickAt(x, y, "left", 1)
            override fun onRightClick(x: Float, y: Float) = clickAt(x, y, "right", 1)
            override fun onDragStart(x: Float, y: Float) {
                lastRemoteX = x
                lastRemoteY = y
                sendRemote(
                    JSONObject().put("type", "mouse_down").put("x", x.toDouble()).put("y", y.toDouble())
                )
            }

            override fun onDragMove(x: Float, y: Float) {
                lastRemoteX = x
                lastRemoteY = y
                sendRemote(
                    JSONObject().put("type", "mouse_move").put("x", x.toDouble()).put("y", y.toDouble())
                )
            }

            override fun onDragEnd() {
                sendRemote(JSONObject().put("type", "mouse_up"))
            }

            override fun onScroll(steps: Int) {
                sendRemote(JSONObject().put("type", "scroll").put("amount", steps))
            }
        }

        // Remote quick controls
        findViewById<View>(R.id.keyKeyboard).setOnClickListener { showKeyboardDialog() }
        findViewById<View>(R.id.keyRightClick).setOnClickListener {
            clickAt(lastRemoteX, lastRemoteY, "right", 1)
        }
        findViewById<View>(R.id.keyDoubleClick).setOnClickListener {
            clickAt(lastRemoteX, lastRemoteY, "left", 2)
        }
        findViewById<View>(R.id.remoteReconnect).setOnClickListener { restartRemote() }
        remoteFullscreenBtn.setOnClickListener { enterRemoteFullscreen() }
        remoteExitFullscreen.setOnClickListener { exitRemoteFullscreen() }
        remoteMonitor.setOnClickListener { showMonitorDialog() }
        remoteSendText.setOnClickListener { submitRemoteText() }
        remoteTextInput.setOnEditorActionListener { _, actionId, _ ->
            if (actionId == EditorInfo.IME_ACTION_SEND || actionId == EditorInfo.IME_ACTION_DONE) {
                submitRemoteText()
                true
            } else {
                false
            }
        }

        val singleKeys = mapOf(
            R.id.keyEsc to "esc",
            R.id.keyEnter to "enter",
            R.id.keyTab to "tab",
            R.id.keyBackspace to "backspace",
            R.id.keyDelete to "delete",
            R.id.keyF5 to "f5",
            R.id.keyUp to "up",
            R.id.keyDown to "down",
            R.id.keyLeft to "left",
            R.id.keyRight to "right",
            R.id.keyVolumeUp to "volumeup",
            R.id.keyVolumeDown to "volumedown",
            R.id.keyVolumeMute to "volumemute"
        )
        singleKeys.forEach { (id, key) ->
            findViewById<View>(id).setOnClickListener { sendKey(key) }
        }
        val hotkeys = mapOf(
            R.id.keyAltTab to arrayOf("alt", "tab"),
            R.id.keyWinD to arrayOf("win", "d"),
            R.id.keyCopy to arrayOf("ctrl", "c"),
            R.id.keyPaste to arrayOf("ctrl", "v"),
            R.id.keyUndo to arrayOf("ctrl", "z"),
            R.id.keySelectAll to arrayOf("ctrl", "a"),
            R.id.keySave to arrayOf("ctrl", "s")
        )
        hotkeys.forEach { (id, keys) ->
            findViewById<View>(id).setOnClickListener { sendHotkey(*keys) }
        }
    }

    // ================================================================ LOGIN ===
    private fun showLogin(url: String, message: String?) {
        loggedIn = false
        stopPolling()
        stopRemote()
        remoteFullscreen = false
        requestedOrientation = ActivityInfo.SCREEN_ORIENTATION_UNSPECIFIED
        applyRemoteMode()
        resetTools()
        hideAllOverlays()
        mainRoot.visibility = View.GONE
        loginScroll.visibility = View.VISIBLE
        loginUrl.setText(url)
        loginPin.setText("")
        pinVisible = false
        applyPinVisibility()
        loginRemember.isChecked = prefs.getBoolean(KEY_REMEMBER, true)
        loginOnlineCode.setText("")
        loginOnlineError.visibility = View.GONE
        updateLoginLanguageButton()
        setLoginLoading(false)
        if (message.isNullOrBlank()) {
            loginError.visibility = View.GONE
        } else {
            loginError.text = message
            loginError.visibility = View.VISIBLE
        }
    }

    private fun applyPinVisibility() {
        loginPin.transformationMethod =
            if (pinVisible) null else PasswordTransformationMethod.getInstance()
        loginPinToggle.setImageResource(if (pinVisible) R.drawable.ic_eye_off else R.drawable.ic_eye)
        loginPinToggle.contentDescription =
            getString(if (pinVisible) R.string.login_hide_pin else R.string.login_show_pin)
        if (loginPin.text.isNotEmpty()) loginPin.setSelection(loginPin.text.length)
    }

    private fun setLoginLoading(loading: Boolean) {
        loginBtn.isEnabled = !loading
        loginBtn.alpha = if (loading) 0.6f else 1f
        loginBtn.text = getString(if (loading) R.string.connecting else R.string.login_connect)
        loginProgress.visibility = if (loading) View.VISIBLE else View.GONE
        loginUrl.isEnabled = !loading
        loginPin.isEnabled = !loading
    }

    private fun showLoginError(message: String) {
        loginError.text = message
        loginError.visibility = View.VISIBLE
    }

    private fun attemptLogin() {
        if (!loginBtn.isEnabled) return
        val baseUrl = ApiClient.normalizeBaseUrl(loginUrl.text.toString())
        if (baseUrl == null) {
            showLoginError(getString(R.string.login_invalid_url))
            return
        }
        val pin = loginPin.text.toString().trim()
        if (pin.length !in 4..12 || !pin.all { it in '0'..'9' }) {
            showLoginError(getString(R.string.login_invalid_pin))
            return
        }
        hideKeyboard(loginPin)
        loginError.visibility = View.GONE
        val remember = loginRemember.isChecked
        setLoginLoading(true)
        ApiClient.login(baseUrl, pin, object : ApiCallback<LoginResult> {
            override fun onSuccess(value: LoginResult) {
                runOnUiThread {
                    if (isFinishing || isDestroyed) return@runOnUiThread
                    applyPinVisibility()
                    val editor = prefs.edit()
                        .putString(KEY_URL, baseUrl)
                        .putBoolean(KEY_REMEMBER, remember)
                    if (remember) {
                        editor.putString(KEY_TOKEN, value.token)
                            .putString(KEY_HOSTNAME, value.hostname)
                    } else {
                        editor.remove(KEY_TOKEN).remove(KEY_HOSTNAME)
                    }
                    editor.apply()
                    sessionHostname = value.hostname
                    api = ApiClient(baseUrl, value.token)
                    loggedIn = true
                    setLoginLoading(false)
                    showMain()
                    startPolling()
                }
            }

            override fun onError(error: ApiException) {
                runOnUiThread {
                    if (isFinishing || isDestroyed) return@runOnUiThread
                    setLoginLoading(false)
                    showLoginError(loginErrorMessage(error))
                }
            }
        })
    }

    private fun loginErrorMessage(error: ApiException): String = when (error.code) {
        401 -> getString(R.string.login_err_bad_pin)
        404 -> getString(R.string.login_err_not_found)
        429 -> getString(R.string.login_err_rate_limited)
        0 -> getString(R.string.login_err_unreachable)
        else -> getString(R.string.error_agent_rejected, error.code, error.message.orEmpty())
    }

    // ------------------------------------------------------------- QR scanner
    // The Windows agent shows a QR code with `pcremote://connect?url=...&pin=...`.
    // Scanning it fills the address + PIN and starts the login right away.

    private fun openQrScan() {
        if (!::qrScanOverlay.isInitialized) return
        if (!packageManager.hasSystemFeature(PackageManager.FEATURE_CAMERA_ANY)) {
            toast(getString(R.string.qr_scan_unavailable))
            return
        }
        if (checkSelfPermission(Manifest.permission.CAMERA) != PackageManager.PERMISSION_GRANTED) {
            qrPendingPermission = true
            requestPermissions(arrayOf(Manifest.permission.CAMERA), REQUEST_QR_CAMERA)
            return
        }
        showQrScanOverlay()
    }

    private fun showQrScanOverlay() {
        if (!::qrScanOverlay.isInitialized) return
        hideKeyboard(loginUrl)
        qrScanHint.text = getString(R.string.qr_scan_hint)
        qrScanOverlay.visibility = View.VISIBLE
        window.addFlags(WindowManager.LayoutParams.FLAG_KEEP_SCREEN_ON)
        if (qrScanPreview.isAvailable) startQrCamera()
    }

    private fun closeQrScan() {
        if (!::qrScanOverlay.isInitialized) return
        stopQrCamera()
        qrDecodePaused = false
        qrPendingPermission = false
        handler.removeCallbacks(qrHintReset)
        if (qrScanOverlay.visibility == View.VISIBLE) {
            qrScanOverlay.visibility = View.GONE
            window.clearFlags(WindowManager.LayoutParams.FLAG_KEEP_SCREEN_ON)
        }
        if (::qrScanHint.isInitialized) qrScanHint.text = getString(R.string.qr_scan_hint)
    }

    override fun onRequestPermissionsResult(
        requestCode: Int,
        permissions: Array<out String>,
        grantResults: IntArray
    ) {
        super.onRequestPermissionsResult(requestCode, permissions, grantResults)
        if (requestCode != REQUEST_QR_CAMERA) return
        val pending = qrPendingPermission
        qrPendingPermission = false
        if (!pending) return
        if (grantResults.isNotEmpty() && grantResults[0] == PackageManager.PERMISSION_GRANTED) {
            showQrScanOverlay()
        } else {
            toast(getString(R.string.qr_scan_permission))
        }
    }

    private fun startQrCamera() {
        if (qrCameraActive) return
        if (!::qrScanOverlay.isInitialized || qrScanOverlay.visibility != View.VISIBLE) return
        if (checkSelfPermission(Manifest.permission.CAMERA) != PackageManager.PERMISSION_GRANTED) {
            toast(getString(R.string.qr_scan_permission))
            closeQrScan()
            return
        }
        val manager = getSystemService(Context.CAMERA_SERVICE) as? CameraManager
        if (manager == null) {
            qrScanHint.text = getString(R.string.qr_scan_unavailable)
            return
        }
        val cameraId: String
        val chars: CameraCharacteristics
        val size: Size
        try {
            val ids = manager.cameraIdList
            if (ids.isEmpty()) {
                qrScanHint.text = getString(R.string.qr_scan_unavailable)
                return
            }
            var chosen: String? = null
            var chosenChars: CameraCharacteristics? = null
            for (id in ids) {
                val c = manager.getCameraCharacteristics(id)
                if (chosen == null) {
                    chosen = id
                    chosenChars = c
                }
                if (c.get(CameraCharacteristics.LENS_FACING) == CameraMetadata.LENS_FACING_BACK) {
                    chosen = id
                    chosenChars = c
                    break
                }
            }
            if (chosen == null || chosenChars == null) {
                qrScanHint.text = getString(R.string.qr_scan_unavailable)
                return
            }
            cameraId = chosen
            chars = chosenChars
            val map = chars.get(CameraCharacteristics.SCALER_STREAM_CONFIGURATION_MAP)
            val sizes = map?.getOutputSizes(ImageFormat.YUV_420_888)
            if (sizes == null || sizes.isEmpty()) {
                qrScanHint.text = getString(R.string.qr_scan_failed)
                return
            }
            size = chooseQrSize(sizes)
        } catch (_: Exception) {
            qrScanHint.text = getString(R.string.qr_scan_failed)
            return
        }
        val surfaceTexture = qrScanPreview.surfaceTexture
        if (surfaceTexture == null) return
        val thread = HandlerThread("qr-scan").also { it.start() }
        val threadHandler = Handler(thread.looper)
        val reader = ImageReader.newInstance(size.width, size.height, ImageFormat.YUV_420_888, 2)
        reader.setOnImageAvailableListener(qrImageListener, threadHandler)
        qrThread = thread
        qrHandler = threadHandler
        qrImageReader = reader
        qrCharacteristics = chars
        qrPreviewSize = size
        qrDecodePaused = false
        qrLastDecodeAt = 0L
        qrCameraActive = true
        surfaceTexture.setDefaultBufferSize(size.width, size.height)
        qrPreviewSurface = Surface(surfaceTexture)
        qrScanPreview.post { applyQrPreviewTransform() }
        try {
            manager.openCamera(cameraId, qrCameraStateCallback, threadHandler)
        } catch (_: Exception) {
            stopQrCamera()
            if (::qrScanHint.isInitialized) qrScanHint.text = getString(R.string.qr_scan_failed)
        }
    }

    private fun stopQrCamera() {
        qrCameraActive = false
        try {
            qrCaptureSession?.close()
        } catch (_: Exception) {
        }
        qrCaptureSession = null
        try {
            qrCameraDevice?.close()
        } catch (_: Exception) {
        }
        qrCameraDevice = null
        try {
            qrImageReader?.close()
        } catch (_: Exception) {
        }
        qrImageReader = null
        try {
            qrPreviewSurface?.release()
        } catch (_: Exception) {
        }
        qrPreviewSurface = null
        qrThread?.quitSafely()
        qrThread = null
        qrHandler = null
        qrCharacteristics = null
        qrPreviewSize = null
        qrDecodePaused = false
        qrLuma = null
    }

    private fun chooseQrSize(sizes: Array<Size>): Size {
        val target = 1280L * 720L
        var best: Size? = null
        var bestScore = Long.MAX_VALUE
        for (size in sizes) {
            if (size.width <= 0 || size.height <= 0) continue
            if (size.width > 1920 || size.height > 1440) continue
            val pixels = size.width.toLong() * size.height.toLong()
            val score = abs(pixels - target)
            if (score < bestScore) {
                bestScore = score
                best = size
            }
        }
        return best
            ?: sizes.minByOrNull { abs(it.width.toLong() * it.height.toLong() - target) }
            ?: sizes[0]
    }

    private fun startQrPreview() {
        val camera = qrCameraDevice ?: return
        val surface = qrPreviewSurface ?: return
        val reader = qrImageReader ?: return
        val threadHandler = qrHandler ?: return
        if (!qrCameraActive) return
        try {
            val request = camera.createCaptureRequest(CameraDevice.TEMPLATE_PREVIEW)
            request.addTarget(surface)
            request.addTarget(reader.surface)
            val afModes = qrCharacteristics?.get(CameraCharacteristics.CONTROL_AF_AVAILABLE_MODES)
            if (afModes != null && afModes.contains(CameraMetadata.CONTROL_AF_MODE_CONTINUOUS_PICTURE)) {
                request.set(CaptureRequest.CONTROL_AF_MODE, CameraMetadata.CONTROL_AF_MODE_CONTINUOUS_PICTURE)
            }
            val captureRequest = request.build()
            camera.createCaptureSession(
                listOf(surface, reader.surface),
                object : CameraCaptureSession.StateCallback() {
                    override fun onConfigured(session: CameraCaptureSession) {
                        if (!qrCameraActive) {
                            try {
                                session.close()
                            } catch (_: Exception) {
                            }
                            return
                        }
                        qrCaptureSession = session
                        try {
                            session.setRepeatingRequest(captureRequest, null, threadHandler)
                        } catch (_: Exception) {
                            showQrCameraError()
                        }
                    }

                    override fun onConfigureFailed(session: CameraCaptureSession) {
                        showQrCameraError()
                    }
                },
                threadHandler
            )
        } catch (_: Exception) {
            showQrCameraError()
        }
    }

    private fun showQrCameraError() {
        runOnUiThread {
            if (qrCameraActive && ::qrScanHint.isInitialized) {
                qrScanHint.text = getString(R.string.qr_scan_failed)
            }
        }
    }

    private fun qrDisplayRotationDegrees(): Int {
        @Suppress("DEPRECATION")
        val rotation = windowManager.defaultDisplay.rotation
        return when (rotation) {
            Surface.ROTATION_90 -> 90
            Surface.ROTATION_180 -> 180
            Surface.ROTATION_270 -> 270
            else -> 0
        }
    }

    /**
     * Center-crops (and rotates with the display) the camera preview inside the
     * full-screen view.
     *
     * Camera2 already rotates preview buffers upright for the device's natural
     * orientation, so the sensor angle must not be applied again here — doing
     * that turned the portrait preview sideways. Only the current display
     * rotation is compensated, matching the sampling-coordinate space that
     * [TextureView.setTransform] expects (view -> texture, the inverse of the
     * content transform).
     */
    private fun applyQrPreviewTransform() {
        if (!::qrScanPreview.isInitialized) return
        val size = qrPreviewSize ?: return
        val viewW = qrScanPreview.width.toFloat()
        val viewH = qrScanPreview.height.toFloat()
        if (viewW <= 0f || viewH <= 0f) return
        val sensor = qrCharacteristics?.get(CameraCharacteristics.SENSOR_ORIENTATION) ?: 90
        val swapped = sensor == 90 || sensor == 270
        val uprightW = if (swapped) size.height.toFloat() else size.width.toFloat()
        val uprightH = if (swapped) size.width.toFloat() else size.height.toFloat()
        val rot = qrDisplayRotationDegrees()
        val rotated = rot == 90 || rot == 270
        val boxW = if (rotated) uprightH else uprightW
        val boxH = if (rotated) uprightW else uprightH
        val fill = maxOf(viewW / boxW, viewH / boxH)
        val matrix = Matrix()
        matrix.postTranslate(-viewW / 2f, -viewH / 2f)
        matrix.postRotate(-rot.toFloat())
        matrix.postScale(1f / fill, 1f / fill)
        matrix.postTranslate(uprightW / 2f, uprightH / 2f)
        qrScanPreview.setTransform(matrix)
    }

    private fun decodeQr(
        reader: MultiFormatReader,
        luma: ByteArray,
        dataWidth: Int,
        dataHeight: Int,
        left: Int,
        top: Int,
        width: Int,
        height: Int
    ): String? {
        if (width <= 0 || height <= 0) return null
        return try {
            val source = PlanarYUVLuminanceSource(luma, dataWidth, dataHeight, left, top, width, height, false)
            val bitmap = BinaryBitmap(HybridBinarizer(source))
            reader.decodeWithState(bitmap).text
        } catch (_: Exception) {
            null
        } finally {
            reader.reset()
        }
    }

    private fun handleQrScanPayload(text: String) {
        if (!qrCameraActive || !::qrScanOverlay.isInitialized || qrScanOverlay.visibility != View.VISIBLE) {
            qrDecodePaused = false
            return
        }
        val parsed = QrConnectPayload.parse(text)
        if (parsed == null) {
            qrScanHint.text = getString(R.string.qr_scan_invalid)
            handler.removeCallbacks(qrHintReset)
            handler.postDelayed(qrHintReset, QR_INVALID_COOLDOWN_MS)
            return
        }
        val pin = parsed.pin?.takeIf { it.length in 4..12 && it.all { ch -> ch in '0'..'9' } }
        closeQrScan()
        loginError.visibility = View.GONE
        loginUrl.setText(parsed.url)
        loginPin.setText(pin.orEmpty())
        pinVisible = false
        applyPinVisibility()
        if (pin != null) {
            attemptLogin()
        } else {
            loginPin.requestFocus()
            toast(getString(R.string.qr_scan_no_pin))
        }
    }

    private val qrHintReset = Runnable {
        if (::qrScanHint.isInitialized) qrScanHint.text = getString(R.string.qr_scan_hint)
        if (qrCameraActive) qrDecodePaused = false
    }

    private val qrImageListener = ImageReader.OnImageAvailableListener { reader ->
        if (!qrCameraActive || qrDecodePaused) {
            try {
                reader.acquireLatestImage()?.close()
            } catch (_: Exception) {
            }
            return@OnImageAvailableListener
        }
        val now = SystemClock.elapsedRealtime()
        if (now - qrLastDecodeAt < QR_DECODE_INTERVAL_MS) {
            try {
                reader.acquireLatestImage()?.close()
            } catch (_: Exception) {
            }
            return@OnImageAvailableListener
        }
        val image = try {
            reader.acquireLatestImage()
        } catch (_: Exception) {
            null
        } ?: return@OnImageAvailableListener
        var decoded: String? = null
        try {
            val plane = image.planes[0]
            val width = image.width
            val height = image.height
            val rowStride = plane.rowStride
            val needed = rowStride * height
            if (width > 0 && height > 0 && needed > 0) {
                var luma = qrLuma
                if (luma == null || luma.size < needed) {
                    luma = ByteArray(needed)
                    qrLuma = luma
                }
                val buffer = plane.buffer
                buffer.rewind()
                val count = minOf(buffer.remaining(), needed)
                buffer.get(luma, 0, count)
                if (count < needed) java.util.Arrays.fill(luma, count, needed, 0)
                qrLastDecodeAt = now
                val readerZxing = MultiFormatReader()
                readerZxing.setHints(qrHints)
                val side = minOf(width, height)
                val cropLeft = (width - side) / 2
                decoded = decodeQr(readerZxing, luma, rowStride, height, cropLeft, 0, side, side)
                    ?: decodeQr(readerZxing, luma, rowStride, height, 0, 0, width, height)
            }
        } catch (_: Exception) {
        } finally {
            try {
                image.close()
            } catch (_: Exception) {
            }
        }
        val text = decoded
        if (text != null && qrCameraActive) {
            qrDecodePaused = true
            runOnUiThread { handleQrScanPayload(text) }
        }
    }

    private val qrCameraStateCallback = object : CameraDevice.StateCallback() {
        override fun onOpened(camera: CameraDevice) {
            if (!qrCameraActive) {
                try {
                    camera.close()
                } catch (_: Exception) {
                }
                return
            }
            qrCameraDevice = camera
            if (::qrScanPreview.isInitialized) {
                qrScanPreview.post { applyQrPreviewTransform() }
            }
            startQrPreview()
        }

        override fun onDisconnected(camera: CameraDevice) {
            if (qrCameraDevice === camera) qrCameraDevice = null
            try {
                camera.close()
            } catch (_: Exception) {
            }
        }

        override fun onError(camera: CameraDevice, error: Int) {
            if (qrCameraDevice === camera) qrCameraDevice = null
            try {
                camera.close()
            } catch (_: Exception) {
            }
            showQrCameraError()
        }

        override fun onClosed(camera: CameraDevice) {
            try {
                camera.close()
            } catch (_: Exception) {
            }
        }
    }

    /**
     * Opens the shared Telegram bot. When the 8-digit pairing code from the When the 8-digit pairing code from the
     * agent window is entered, the bot deep link starts the chat with that
     * code so linking is one tap. The bot itself asks for confirmation before
     * running any remote command.
     */
    private fun openTelegramBot() {
        val code = loginOnlineCode.text.toString().trim()
        if (code.isNotEmpty() && (code.length != 8 || !code.all { it.isDigit() })) {
            loginOnlineError.text = getString(R.string.online_code_invalid)
            loginOnlineError.visibility = View.VISIBLE
            return
        }
        loginOnlineError.visibility = View.GONE
        val username = getString(R.string.online_bot_username).trim().removePrefix("@")
        val url = if (code.isEmpty()) {
            "https://t.me/$username"
        } else {
            "https://t.me/$username?start=$code"
        }
        hideKeyboard(loginOnlineCode)
        try {
            startActivity(Intent(Intent.ACTION_VIEW, Uri.parse(url)))
        } catch (_: ActivityNotFoundException) {
            loginOnlineError.text = getString(R.string.online_open_failed)
            loginOnlineError.visibility = View.VISIBLE
        }
    }

    private fun showMain() {
        loginScroll.visibility = View.GONE
        mainRoot.visibility = View.VISIBLE
        hideAllOverlays()
        currentTab = TAB_DASHBOARD
        applyTabVisibility()
        updateBottomNav()
        topHostname.text = sessionHostname
            .ifBlank { prefs.getString(KEY_HOSTNAME, null).orEmpty() }
            .ifBlank { getString(R.string.default_host) }
        setOnline(false, getString(R.string.connecting))
        resetDashboard()
        resetProcesses()
        resetDisks()
        resetRemoteUi()
        resetTerminal()
        resetTools()
        applyRemoteMode()
    }

    // ------------------------------------------------------------- overlays
    private fun dismissTopOverlay(): Boolean {
        if (::qrScanOverlay.isInitialized && qrScanOverlay.visibility == View.VISIBLE) {
            closeQrScan()
            return true
        }
        if (::imageOverlay.isInitialized && imageOverlay.visibility == View.VISIBLE) {
            closePreview()
            return true
        }
        if (::monitorOverlay.isInitialized && monitorOverlay.visibility == View.VISIBLE) {
            hideMonitorDialog()
            return true
        }
        if (::nameOverlay.isInitialized && nameOverlay.visibility == View.VISIBLE) {
            hideNameDialog()
            return true
        }
        if (::keyboardOverlay.isInitialized && keyboardOverlay.visibility == View.VISIBLE) {
            hideKeyboardDialog()
            return true
        }
        if (::confirmOverlay.isInitialized && confirmOverlay.visibility == View.VISIBLE) {
            hideConfirm()
            return true
        }
        if (::themeOverlay.isInitialized && themeOverlay.visibility == View.VISIBLE) {
            hideThemeDialog()
            return true
        }
        if (::languageOverlay.isInitialized && languageOverlay.visibility == View.VISIBLE) {
            hideLanguageDialog()
            return true
        }
        if (::settingsOverlay.isInitialized && settingsOverlay.visibility == View.VISIBLE) {
            hideSettings()
            return true
        }
        return false
    }

    private fun hideAllOverlays() {
        if (!::overlayRoot.isInitialized) return
        closePreview()
        closeQrScan()
        hideMonitorDialog()
        hideNameDialog()
        hideKeyboardDialog()
        hideConfirm()
        hideThemeDialog()
        hideLanguageDialog()
        hideSettings()
        handler.removeCallbacks(hideToastRunnable)
        toastPill.visibility = View.GONE
    }

    private fun showSettingsDialog() {
        val baseUrl = prefs.getString(KEY_URL, "").orEmpty()
        val host = sessionHostname
            .ifBlank { prefs.getString(KEY_HOSTNAME, "").orEmpty() }
            .ifBlank { getString(R.string.default_host) }
        sheetHost.text = host
        sheetAddress.text = baseUrl.ifBlank { "—" }
        val version = try {
            packageManager.getPackageInfo(packageName, 0).versionName
        } catch (e: Exception) {
            null
        } ?: "1.8.7"
        sheetVersion.text = getString(R.string.settings_version_format, version)
        sheetLanguageValue.text = currentLangLabel()
        sheetThemeValue.text = currentThemeLabel()
        renderUpdateState(appUpdater.state)
        settingsOverlay.visibility = View.VISIBLE
        settingsSheet.animate().cancel()
        settingsSheet.translationY = resources.displayMetrics.heightPixels.toFloat()
        settingsSheet.alpha = 0f
        settingsSheet.post {
            settingsSheet.animate()
                .translationY(0f)
                .alpha(1f)
                .setDuration(190L)
                .start()
        }
    }

    /**
     * Tapping the update row: starts check + download when idle, or opens the
     * system installer when a verified APK is already waiting.
     */
    private fun onUpdateRowClick() {
        when (appUpdater.state) {
            is AppUpdater.State.Ready -> {
                val result = appUpdater.installReady(this)
                if (result == AppUpdater.InstallResult.NEEDS_PERMISSION) {
                    updatePermissionPending = true
                }
            }
            is AppUpdater.State.Checking, is AppUpdater.State.Downloading -> Unit
            else -> appUpdater.start()
        }
        renderUpdateState(appUpdater.state)
    }

    private fun renderUpdateState(state: AppUpdater.State) {
        if (!::sheetUpdateValue.isInitialized) return
        val text = when (state) {
            is AppUpdater.State.Idle -> getString(R.string.update_status_idle)
            is AppUpdater.State.Checking -> getString(R.string.update_status_checking)
            is AppUpdater.State.UpToDate -> getString(R.string.update_status_up_to_date, state.version)
            is AppUpdater.State.Downloading -> getString(
                R.string.update_status_downloading,
                state.release.version,
                state.percent
            )
            is AppUpdater.State.Ready -> getString(R.string.update_status_ready, state.release.version)
            is AppUpdater.State.Failed -> getString(R.string.update_status_failed, state.message)
        }
        sheetUpdateValue.text = text
        val color = when (state) {
            is AppUpdater.State.UpToDate, is AppUpdater.State.Ready -> R.attr.emerald_bright
            is AppUpdater.State.Failed -> R.attr.danger
            is AppUpdater.State.Checking, is AppUpdater.State.Downloading -> R.attr.cyan
            is AppUpdater.State.Idle -> R.attr.primary
        }
        sheetUpdateValue.setTextColor(themeColor(color))
        sheetUpdateRow.isEnabled = state !is AppUpdater.State.Checking && state !is AppUpdater.State.Downloading
    }

    private fun hideSettings() {
        if (!::settingsOverlay.isInitialized) return
        settingsSheet.animate().cancel()
        settingsSheet.translationY = 0f
        settingsSheet.alpha = 1f
        settingsOverlay.visibility = View.GONE
    }

    private fun currentLangLabel(): String = when (currentLangMode()) {
        Lang.MODE_ARABIC -> getString(R.string.lang_arabic)
        Lang.MODE_ENGLISH -> getString(R.string.lang_english)
        else -> getString(R.string.lang_system)
    }

    /** Lets the user pick system language, Arabic or English. */
    private fun showLanguageDialog() {
        val mode = currentLangMode()
        langCheckSystem.visibility = if (mode == Lang.MODE_SYSTEM) View.VISIBLE else View.INVISIBLE
        langCheckArabic.visibility = if (mode == Lang.MODE_ARABIC) View.VISIBLE else View.INVISIBLE
        langCheckEnglish.visibility = if (mode == Lang.MODE_ENGLISH) View.VISIBLE else View.INVISIBLE
        languageOverlay.visibility = View.VISIBLE
    }

    private fun hideLanguageDialog() {
        if (::languageOverlay.isInitialized) languageOverlay.visibility = View.GONE
    }

    private fun currentLangMode(): String = Lang.normalizeMode(prefs.getString(KEY_LANG, null))

    /** Saves the choice and recreates the activity so every string/layout is rebuilt. */
    private fun setLanguageMode(mode: String) {
        val normalized = Lang.normalizeMode(mode)
        if (normalized == currentLangMode()) return
        prefs.edit().putString(KEY_LANG, normalized).apply()
        recreate()
    }

    private fun toggleLanguage() {
        setLanguageMode(Lang.otherMode(Lang.isArabic(this)))
    }

    private fun currentThemeLabel(): String =
        getString(Themes.entry(Themes.current(prefs)).nameRes)

    /** Lets the user pick one of the built-in themes; the choice applies immediately. */
    private fun showThemeDialog() {
        val current = Themes.current(prefs)
        themeList.removeAllViews()
        val inflater = LayoutInflater.from(this)
        val swatchIds = intArrayOf(
            R.id.themeSwatch1, R.id.themeSwatch2, R.id.themeSwatch3, R.id.themeSwatch4
        )
        for ((index, entry) in Themes.entries.withIndex()) {
            val row = inflater.inflate(R.layout.item_theme, themeList, false)
            for (i in swatchIds.indices) {
                row.findViewById<View>(swatchIds[i]).backgroundTintList =
                    ColorStateList.valueOf(entry.swatches[i])
            }
            row.findViewById<TextView>(R.id.themeName).setText(entry.nameRes)
            row.findViewById<ImageView>(R.id.themeCheck).visibility =
                if (entry.id == current) View.VISIBLE else View.INVISIBLE
            row.setOnClickListener {
                hideThemeDialog()
                setThemeId(entry.id)
            }
            val lp = LinearLayout.LayoutParams(
                LinearLayout.LayoutParams.MATCH_PARENT,
                LinearLayout.LayoutParams.WRAP_CONTENT
            )
            if (index > 0) lp.topMargin = dp(6)
            themeList.addView(row, lp)
        }
        // Clamp the list height on short screens so the card (title + list +
        // cancel button) always fits. Measured synchronously: the overlay is
        // still GONE here, so themeScroll.height would be stale in a post{}.
        val maxListHeight = (resources.displayMetrics.heightPixels * 0.56f).roundToInt()
        val listWidth = (resources.displayMetrics.widthPixels - dp(22 + 22 + 18 + 18)).coerceAtLeast(0)
        themeList.measure(
            View.MeasureSpec.makeMeasureSpec(listWidth, View.MeasureSpec.AT_MOST),
            View.MeasureSpec.makeMeasureSpec(0, View.MeasureSpec.UNSPECIFIED)
        )
        val scrollLp = themeScroll.layoutParams
        val targetHeight = if (themeList.measuredHeight > maxListHeight) {
            maxListHeight
        } else {
            ViewGroup.LayoutParams.WRAP_CONTENT
        }
        if (scrollLp.height != targetHeight) {
            scrollLp.height = targetHeight
            themeScroll.layoutParams = scrollLp
        }
        themeOverlay.visibility = View.VISIBLE
    }

    private fun hideThemeDialog() {
        if (::themeOverlay.isInitialized) themeOverlay.visibility = View.GONE
    }

    /** Saves the choice and recreates the activity so every screen uses the new style. */
    private fun setThemeId(id: String) {
        val normalized = Themes.normalize(id)
        if (normalized == Themes.current(prefs)) return
        Themes.save(prefs, normalized)
        recreate()
    }

    private fun updateLoginLanguageButton() {
        loginLang.text = getString(if (Lang.isArabic(this)) R.string.lang_english else R.string.lang_arabic)
    }

    private fun showConfirm(
        title: String,
        message: String,
        positive: String,
        danger: Boolean,
        onConfirm: () -> Unit
    ) {
        confirmAction = onConfirm
        confirmTitle.text = title
        confirmMessage.text = message
        confirmOk.text = positive
        confirmOk.setBackgroundResource(if (danger) R.drawable.bg_button_danger else R.drawable.bg_button_primary)
        confirmOk.setTextColor(themeColor(if (danger) R.attr.white else R.attr.on_accent))
        confirmOverlay.visibility = View.VISIBLE
        confirmOk.animate().cancel()
        confirmOk.scaleX = 0.96f
        confirmOk.scaleY = 0.96f
        confirmOk.animate().scaleX(1f).scaleY(1f).setDuration(160L).start()
    }

    private fun hideConfirm() {
        if (!::confirmOverlay.isInitialized) return
        confirmOverlay.visibility = View.GONE
        confirmAction = null
    }

    private fun logoutToLogin(message: String?) {
        val savedUrl = prefs.getString(KEY_URL, "").orEmpty()
        prefs.edit().remove(KEY_TOKEN).remove(KEY_HOSTNAME).apply()
        api = null
        loggedIn = false
        sessionHostname = ""
        stopPolling()
        stopRemote()
        showLogin(savedUrl, message)
    }

    /** Called on the UI thread when the agent rejects our token. */
    private fun handleUnauthorized(message: String) {
        if (!loggedIn) return
        logoutToLogin(message)
    }

    // ============================================================== POLLING ===
    private fun startPolling() {
        if (!loggedIn || !appVisible) return
        polling = true
        handler.removeCallbacks(pollRunnable)
        if (currentTab == TAB_REMOTE) {
            startRemote()
        } else if (currentTab == TAB_TERMINAL) {
            termResume()
        } else {
            handler.post(pollRunnable)
        }
    }

    private fun stopPolling() {
        polling = false
        handler.removeCallbacks(pollRunnable)
    }

    private fun refreshCurrentTab(force: Boolean) {
        if (!loggedIn || !appVisible) return
        when (currentTab) {
            TAB_DASHBOARD -> loadSystem()
            TAB_PROCESSES -> loadProcesses(force)
            TAB_DISKS -> loadDisks()
            TAB_TERMINAL -> termResume()
            TAB_TOOLS -> refreshTools()
        }
    }

    private fun selectTab(tab: Int, refresh: Boolean) {
        if (tab == currentTab && !refresh) {
            when {
                tab == TAB_REMOTE && remoteSession == null -> restartRemote()
                tab != TAB_REMOTE -> refreshCurrentTab(force = true)
            }
            return
        }
        val previous = currentTab
        currentTab = tab
        applyTabVisibility()
        updateBottomNav()
        if (previous == TAB_REMOTE && tab != TAB_REMOTE) leaveRemoteTab() else applyRemoteMode()
        if (previous == TAB_TERMINAL && tab != TAB_TERMINAL) handler.removeCallbacks(termPollRunnable)
        if (!loggedIn) return
        if (tab == TAB_REMOTE) {
            handler.removeCallbacks(pollRunnable)
            if (appVisible) startRemote()
        } else if (tab == TAB_TERMINAL) {
            handler.removeCallbacks(pollRunnable)
            if (appVisible) termResume()
        } else if (appVisible) {
            handler.removeCallbacks(pollRunnable)
            handler.post(pollRunnable)
            if (tab == TAB_TOOLS) ensureToolsLoaded()
        }
    }

    private fun applyTabVisibility() {
        dashboardView.visibility = if (currentTab == TAB_DASHBOARD) View.VISIBLE else View.GONE
        processesView.visibility = if (currentTab == TAB_PROCESSES) View.VISIBLE else View.GONE
        disksView.visibility = if (currentTab == TAB_DISKS) View.VISIBLE else View.GONE
        toolsView.visibility = if (currentTab == TAB_TOOLS) View.VISIBLE else View.GONE
        remoteView.visibility = if (currentTab == TAB_REMOTE) View.VISIBLE else View.GONE
        terminalView.visibility = if (currentTab == TAB_TERMINAL) View.VISIBLE else View.GONE
    }

    private fun updateBottomNav() {
        val tabs = intArrayOf(
            R.id.tabDashboard, R.id.tabProcesses, R.id.tabDisks,
            R.id.tabTools, R.id.tabRemote, R.id.tabTerminal
        )
        val icons = intArrayOf(
            R.id.tabDashboardIcon, R.id.tabProcessesIcon, R.id.tabDisksIcon,
            R.id.tabToolsIcon, R.id.tabRemoteIcon, R.id.tabTerminalIcon
        )
        val labels = intArrayOf(
            R.id.tabDashboardLabel, R.id.tabProcessesLabel, R.id.tabDisksLabel,
            R.id.tabToolsLabel, R.id.tabRemoteLabel, R.id.tabTerminalLabel
        )
        val labelStrings = intArrayOf(
            R.string.tab_home, R.string.tab_processes, R.string.tab_disks,
            R.string.tab_tools, R.string.tab_remote, R.string.tab_terminal
        )
        // Visual left-to-right order is Home, Processes, Disks, Tools, Remote,
        // Terminal, which is not the TAB_* constant order; map each slot to its
        // tab id before checking which one is selected.
        val tabIds = intArrayOf(
            TAB_DASHBOARD, TAB_PROCESSES, TAB_DISKS,
            TAB_TOOLS, TAB_REMOTE, TAB_TERMINAL
        )
        for (i in tabs.indices) {
            val selected = currentTab == tabIds[i]
            val icon = findViewById<ImageView>(icons[i])
            val label = findViewById<TextView>(labels[i])
            val color = ThemeSkin.navColor(this, selected)
            icon.imageTintList = ColorStateList.valueOf(color)
            label.setTextColor(color)
            label.text = ThemeSkin.navLabel(this, getString(labelStrings[i]))
            label.typeface = resources.getFont(if (selected) R.font.cairo_bold else R.font.cairo_regular)
            val tab = findViewById<View>(tabs[i])
            tab.setBackgroundResource(if (selected) R.drawable.bg_nav_active else 0)
        }
    }

    private fun setOnline(online: Boolean, label: String? = null) {
        statusDot.setBackgroundResource(
            when {
                online -> R.drawable.bg_dot_online
                label != null -> R.drawable.bg_dot_idle
                else -> R.drawable.bg_dot_offline
            }
        )
        statusText.text = ThemeSkin.status(this, online, label, getString(if (online) R.string.status_online else R.string.status_offline))
        statusText.setTextColor(
            themeColor(
                when {
                    online -> R.attr.primary
                    label != null -> R.attr.text_secondary
                    else -> R.attr.danger
                }
            )
        )
    }

    // ============================================================= DASHBOARD ===
    private fun resetDashboard() {
        dashboardLoading = false
        dashHostname.text = getString(R.string.default_host)
        dashOs.text = "—"
        dashUptime.text = "—"
        dashBattery.text = "—"
        dashBatteryChip.visibility = View.GONE
        dashUser.text = "—"
        dashCpuModel.text = "—"
        dashCpu.text = "—"
        dashCpuSub.text = "—"
        dashCpuBar.progress = 0
        dashCpuEq?.progress = 0
        dashCpuTempChip.visibility = View.GONE
        dashCpuTemp.text = ""
        dashGpuCard.visibility = View.GONE
        dashGpuName.text = "—"
        dashGpu.text = "—"
        dashGpuSub.text = "—"
        dashGpuBar.progress = 0
        dashGpuEq?.progress = 0
        dashGpuTempChip.visibility = View.GONE
        dashGpuTemp.text = ""
        dashRam.text = "—"
        dashRamSub.text = "—"
        dashRamBar.progress = 0
    }

    private fun loadSystem() {
        if (dashboardLoading || !loggedIn) return
        val client = api ?: return
        dashboardLoading = true
        client.getSystem(object : ApiCallback<SystemInfo> {
            override fun onSuccess(value: SystemInfo) {
                runOnUiThread {
                    if (api !== client || !loggedIn) return@runOnUiThread
                    dashboardLoading = false
                    renderSystem(value)
                    setOnline(true)
                }
            }

            override fun onError(error: ApiException) {
                runOnUiThread {
                    if (api !== client || !loggedIn) return@runOnUiThread
                    dashboardLoading = false
                    if (error.isUnauthorized) {
                        handleUnauthorized(getString(R.string.session_expired))
                    } else {
                        setOnline(false)
                    }
                }
            }
        })
    }

    private fun renderSystem(info: SystemInfo) {
        if (info.hostname.isNotBlank()) {
            sessionHostname = info.hostname
            topHostname.text = info.hostname
        }
        dashHostname.text = info.hostname
        dashOs.text = info.os
        dashUptime.text = Fmt.uptime(info.uptimeSeconds, resources)
        dashUser.text = info.user.substringAfterLast('\\').ifBlank { "—" }

        val battery = info.batteryPercent
        if (battery == null) {
            dashBattery.text = "—"
            dashBatteryChip.visibility = View.GONE
        } else {
            val pct = Fmt.percent(battery, 0)
            dashBattery.text = if (info.batteryPlugged == true) {
                getString(R.string.battery_plugged, pct)
            } else {
                pct
            }
            val batteryColor = when {
                battery < 15.0 -> R.attr.danger
                battery < 35.0 -> R.attr.warning
                else -> R.attr.emerald_bright
            }
            dashBatteryChip.text = pct
            dashBatteryChip.setTextColor(themeColor(batteryColor))
            dashBatteryChip.setBackgroundResource(
                when {
                    battery < 15.0 -> R.drawable.bg_chip_danger
                    battery < 35.0 -> R.drawable.bg_chip_warning
                    else -> R.drawable.bg_chip_emerald
                }
            )
            dashBatteryChip.visibility = View.VISIBLE
        }

        dashCpuModel.text = info.cpuName ?: "—"
        dashCpu.text = Fmt.percent(info.cpuPercent, 1)
        setBarLevel(dashCpuBar, info.cpuPercent, emeraldBase = false)
        dashCpuEq?.progress = info.cpuPercent.roundToInt().coerceIn(0, 100)
        val freq = info.cpuFreqMhz?.takeIf { it > 0 }?.let { " • ${Fmt.number(it / 1000.0, 2)} GHz" }.orEmpty()
        val cores = if (info.cpuPhysical > 0) info.cpuPhysical else info.cpuCount
        dashCpuSub.text = getString(R.string.dash_cores, cores, info.cpuCount, freq)
        updateTempChip(
            dashCpuTempChip, dashCpuTempIcon, dashCpuTemp,
            info.cpuTempC, R.string.dash_cpu_temp_desc, sky = false
        )

        val gpuName = info.gpuName
        val gpuPercent = info.gpuPercent
        val gpuTemp = info.gpuTempC
        if (gpuName == null && gpuPercent == null && gpuTemp == null) {
            dashGpuCard.visibility = View.GONE
        } else {
            dashGpuCard.visibility = View.VISIBLE
            dashGpuName.text = gpuName ?: "—"
            // The Glass dashboard draws the GPU dial in the emerald tone like the reference.
            val glassGpu = Themes.current(prefs) == "glass"
            if (gpuPercent == null) {
                dashGpu.text = "—"
                setBarLevel(dashGpuBar, 0.0, emeraldBase = glassGpu, forceTone = if (glassGpu) "emerald" else "cyan")
                dashGpuEq?.progress = 0
            } else {
                dashGpu.text = Fmt.percent(gpuPercent, 0)
                setBarLevel(dashGpuBar, gpuPercent, emeraldBase = glassGpu)
                dashGpuEq?.progress = gpuPercent.roundToInt().coerceIn(0, 100)
            }
            updateTempChip(
                dashGpuTempChip, dashGpuTempIcon, dashGpuTemp,
                gpuTemp, R.string.dash_gpu_temp_desc, sky = true
            )
            val vramUsed = info.gpuMemoryUsed
            val vramTotal = info.gpuMemoryTotal
            val vramText = when {
                vramTotal != null && vramTotal > 0 ->
                    getString(R.string.dash_gpu_vram, Fmt.bytes(vramUsed ?: 0L), Fmt.bytes(vramTotal))
                vramUsed != null -> getString(R.string.dash_gpu_vram_used, Fmt.bytes(vramUsed))
                else -> null
            }
            val hotspot = info.gpuHotspotC?.let {
                getString(R.string.dash_hotspot, Fmt.temperature(it))
            }
            dashGpuSub.text = listOfNotNull(vramText, hotspot).joinToString(" • ").ifEmpty { "—" }
        }

        dashRam.text = Fmt.percent(info.memoryPercent, 1)
        setBarLevel(dashRamBar, info.memoryPercent, emeraldBase = true)
        dashRamSub.text = getString(R.string.dash_ram_usage, Fmt.bytes(info.memoryUsed), Fmt.bytes(info.memoryTotal))
    }

    private fun levelColor(percent: Double, primaryBase: Int): Int = when {
        percent >= 85.0 -> R.attr.danger
        percent >= 65.0 -> R.attr.warning
        else -> primaryBase
    }

    private fun levelProgress(percent: Double, emeraldBase: Boolean): Int = when {
        percent >= 85.0 -> R.drawable.progress_rose
        percent >= 65.0 -> R.drawable.progress_amber
        emeraldBase -> R.drawable.progress_emerald
        else -> R.drawable.progress_cyan
    }

    /**
     * Updates a themed meter while keeping its presentation (bar, ring gauge or
     * equalizer) and only swapping the severity tone (emerald/cyan/amber/rose).
     */
    private fun setBarLevel(bar: ProgressBar, percent: Double, emeraldBase: Boolean, forceTone: String? = null) {
        val tone = forceTone ?: when {
            percent >= 85.0 -> "rose"
            percent >= 65.0 -> "amber"
            emeraldBase -> "emerald"
            else -> "cyan"
        }
        val old = bar.progressDrawable as? ThemeBarDrawable
        if (old != null) {
            if (old.toneName != tone) {
                bar.progressDrawable = ThemeBarDrawable(this, tone, old.modeName, old.hasLabel)
            }
        } else {
            bar.progressDrawable = getDrawable(levelProgress(percent, emeraldBase))
        }
        bar.progress = percent.roundToInt().coerceIn(0, 100)
    }

    /** Shows a temperature pill; hidden when the agent reports no sensor. */
    private fun updateTempChip(
        container: View,
        icon: ImageView,
        label: TextView,
        tempC: Double?,
        descRes: Int,
        sky: Boolean
    ) {
        if (tempC == null) {
            container.visibility = View.GONE
            return
        }
        val colorRes = when {
            tempC >= 85.0 -> R.attr.danger
            tempC >= 70.0 -> R.attr.warning
            sky -> R.attr.cyan
            else -> R.attr.emerald_bright
        }
        val background = when {
            tempC >= 85.0 -> R.drawable.bg_chip_danger
            tempC >= 70.0 -> R.drawable.bg_chip_warning
            sky -> R.drawable.bg_chip_sky
            else -> R.drawable.bg_chip_emerald
        }
        val formatted = Fmt.temperature(tempC)
        val color = themeColor(colorRes)
        label.text = getString(R.string.dash_temp_value, formatted)
        label.contentDescription = getString(descRes, formatted)
        label.setTextColor(color)
        icon.imageTintList = ColorStateList.valueOf(color)
        container.setBackgroundResource(background)
        container.visibility = View.VISIBLE
    }

    // ================================================================= POWER ===
    private fun confirmPower(action: String) {
        if (!loggedIn) return
        val title: String
        val message: String
        val positive: String
        val danger: Boolean
        when (action) {
            ACTION_SHUTDOWN -> {
                title = getString(R.string.power_shutdown_title)
                message = getString(R.string.power_shutdown_msg)
                positive = getString(R.string.power_shutdown_confirm)
                danger = true
            }

            ACTION_RESTART -> {
                title = getString(R.string.power_restart_title)
                message = getString(R.string.power_restart_msg)
                positive = getString(R.string.power_restart_confirm)
                danger = true
            }

            ACTION_LOCK -> {
                title = getString(R.string.power_lock_title)
                message = getString(R.string.power_lock_msg)
                positive = getString(R.string.power_lock_confirm)
                danger = false
            }

            else -> {
                title = getString(R.string.power_cancel_title)
                message = getString(R.string.power_cancel_msg)
                positive = getString(R.string.power_cancel_confirm)
                danger = false
            }
        }
        showConfirm(title, message, positive, danger) { performPower(action) }
    }

    private fun performPower(action: String) {
        if (powerBusy || !loggedIn) return
        val client = api ?: return
        powerBusy = true
        client.power(action, object : ApiCallback<PowerResult> {
            override fun onSuccess(value: PowerResult) {
                runOnUiThread {
                    powerBusy = false
                    if (api !== client || !loggedIn) return@runOnUiThread
                    val message = when {
                        value.dryRun -> getString(R.string.power_dry_run)
                        action == ACTION_SHUTDOWN -> getString(R.string.power_shutting_down)
                        action == ACTION_RESTART -> getString(R.string.power_restarting)
                        action == ACTION_LOCK -> getString(R.string.power_locked)
                        action == ACTION_CANCEL -> getString(R.string.power_cancelled)
                        else -> value.message
                    }
                    toast(message)
                }
            }

            override fun onError(error: ApiException) {
                runOnUiThread {
                    powerBusy = false
                    if (api !== client || !loggedIn) return@runOnUiThread
                    if (error.isUnauthorized) {
                        handleUnauthorized(getString(R.string.session_expired))
                    } else {
                        setOnline(false)
                        toast(powerErrorMessage(error, action))
                    }
                }
            }
        })
    }

    private fun powerErrorMessage(error: ApiException, action: String): String = when {
        error.code == 0 -> getString(R.string.power_err_unreachable)
        action == ACTION_CANCEL && error.code == 409 -> getString(R.string.power_err_none_scheduled)
        else -> getString(R.string.power_err_failed, error.message.orEmpty())
    }

    // ============================================================= PROCESSES ===
    private fun resetProcesses() {
        procRequestSeq++
        procLoading = false
        procFirstLoad = true
        procQuery = ""
        procSort = "cpu"
        procSearch.setText("")
        handler.removeCallbacks(searchDebounce)
        updateSortChips()
        processAdapter?.submit(emptyList())
        procCount.text = "—"
        procEmpty.visibility = View.GONE
        procLoadingView.visibility = View.GONE
    }

    private fun setProcSort(sort: String) {
        if (procSort == sort) return
        procSort = sort
        updateSortChips()
        loadProcesses(force = true)
    }

    private fun updateSortChips() {
        val chips = listOf(
            procSortCpu to "cpu",
            procSortMemory to "memory",
            procSortName to "name"
        )
        for ((view, value) in chips) {
            val selected = value == procSort
            view.setBackgroundResource(if (selected) R.drawable.bg_chip_selected else R.drawable.bg_chip)
            view.setTextColor(themeColor(if (selected) R.attr.primary else R.attr.text_secondary))
            view.typeface = resources.getFont(if (selected) R.font.cairo_bold else R.font.cairo_regular)
            val h = dp(6)
            val w = dp(11)
            view.setPadding(w, h, w, h)
        }
    }

    private fun loadProcesses(force: Boolean) {
        if (!loggedIn) return
        if (!force && procLoading) return
        val client = api ?: return
        val query = procSearch.text.toString().trim()
        procQuery = query
        val seq = ++procRequestSeq
        procLoading = true
        if (procFirstLoad) procLoadingView.visibility = View.VISIBLE

        client.getProcesses(procSort, query, object : ApiCallback<ProcessList> {
            override fun onSuccess(value: ProcessList) {
                runOnUiThread {
                    if (api !== client || !loggedIn || seq != procRequestSeq) return@runOnUiThread
                    procLoading = false
                    procFirstLoad = false
                    procLoadingView.visibility = View.GONE
                    processAdapter?.submit(value.processes)
                    procCount.text = if (query.isNotBlank()) {
                        getString(R.string.proc_count_filtered, value.processes.size, value.total)
                    } else {
                        getString(R.string.proc_count_total, value.total)
                    }
                    if (value.processes.isEmpty()) {
                        procEmpty.visibility = View.VISIBLE
                        procEmptyText.text = if (query.isNotBlank()) {
                            getString(R.string.proc_empty_search, query)
                        } else {
                            getString(R.string.proc_empty)
                        }
                    } else {
                        procEmpty.visibility = View.GONE
                    }
                    setOnline(true)
                }
            }

            override fun onError(error: ApiException) {
                runOnUiThread {
                    if (api !== client || !loggedIn || seq != procRequestSeq) return@runOnUiThread
                    procLoading = false
                    procFirstLoad = false
                    procLoadingView.visibility = View.GONE
                    if (error.isUnauthorized) {
                        handleUnauthorized(getString(R.string.session_expired))
                    } else {
                        setOnline(false)
                        if ((processAdapter?.count ?: 0) == 0) {
                            procEmpty.visibility = View.VISIBLE
                            procEmptyText.text = getString(R.string.proc_load_failed)
                        }
                    }
                }
            }
        })
    }

    private fun confirmKill(process: ProcessInfo) {
        if (process.protected) {
            toast(getString(R.string.proc_protected_toast))
            return
        }
        showConfirm(
            getString(R.string.proc_kill_title, process.name),
            getString(R.string.proc_kill_msg),
            getString(R.string.proc_kill_confirm),
            danger = true
        ) { performKill(process) }
    }

    private fun performKill(process: ProcessInfo) {
        val client = api ?: return
        if (!loggedIn) return
        client.killProcess(process.pid, object : ApiCallback<String> {
            override fun onSuccess(value: String) {
                runOnUiThread {
                    if (api !== client || !loggedIn) return@runOnUiThread
                    toast(getString(R.string.proc_killed, process.name))
                    loadProcesses(force = true)
                }
            }

            override fun onError(error: ApiException) {
                runOnUiThread {
                    if (api !== client || !loggedIn) return@runOnUiThread
                    if (error.isUnauthorized) {
                        handleUnauthorized(getString(R.string.session_expired))
                    } else {
                        toast(killErrorMessage(error))
                        loadProcesses(force = true)
                    }
                }
            }
        })
    }

    private fun killErrorMessage(error: ApiException): String {
        val detail = error.message.orEmpty()
        return when {
            error.code == 0 -> getString(R.string.power_err_unreachable)
            error.code == 403 && detail.contains("PC Remote", ignoreCase = true) ->
                getString(R.string.proc_err_self)
            error.code == 403 && detail.contains("Access denied", ignoreCase = true) ->
                getString(R.string.proc_err_access)
            error.code == 403 -> getString(R.string.proc_err_protected)
            error.code == 404 -> getString(R.string.proc_err_gone)
            else -> getString(R.string.proc_err_failed, detail)
        }
    }

    // ================================================================= DISKS ===
    private fun resetDisks() {
        disksRequestSeq++
        disksLoading = false
        disksLoadedAt = 0L
        disksContainer.removeAllViews()
        disksEmpty.visibility = View.GONE
        disksTitle.text = getString(R.string.disks_title)
        disksSummary.text = getString(R.string.disks_loading)
    }

    private fun loadDisks() {
        if (disksLoading || !loggedIn) return
        val client = api ?: return
        disksLoading = true
        val seq = ++disksRequestSeq
        client.getDisks(object : ApiCallback<List<DiskInfo>> {
            override fun onSuccess(value: List<DiskInfo>) {
                runOnUiThread {
                    if (api !== client || !loggedIn || seq != disksRequestSeq) return@runOnUiThread
                    disksLoading = false
                    disksLoadedAt = SystemClock.elapsedRealtime()
                    renderDisks(value)
                    setOnline(true)
                }
            }

            override fun onError(error: ApiException) {
                runOnUiThread {
                    if (api !== client || !loggedIn || seq != disksRequestSeq) return@runOnUiThread
                    disksLoading = false
                    disksLoadedAt = SystemClock.elapsedRealtime()
                    if (error.isUnauthorized) {
                        handleUnauthorized(getString(R.string.session_expired))
                    } else {
                        setOnline(false)
                        if (disksContainer.childCount == 0) {
                            disksSummary.text = getString(R.string.disks_load_failed)
                            disksEmpty.visibility = View.VISIBLE
                            disksEmptyText.text = getString(R.string.disks_unreachable)
                        }
                    }
                }
            }
        })
    }

    private fun renderDisks(disks: List<DiskInfo>) {
        disksContainer.removeAllViews()
        if (disks.isEmpty()) {
            disksTitle.text = getString(R.string.disks_title)
            disksSummary.text = "—"
            disksEmpty.visibility = View.VISIBLE
            disksEmptyText.text = getString(R.string.disks_none)
            return
        }
        disksTitle.text = getString(R.string.disks_title_count, disks.size)
        disksEmpty.visibility = View.GONE
        var total = 0L
        var used = 0L
        var free = 0L
        val inflater = LayoutInflater.from(this)
        for (disk in disks) {
            total += disk.total
            used += disk.used
            free += disk.free
            val card = inflater.inflate(R.layout.item_disk, disksContainer, false)
            val percent = disk.percent.coerceIn(0.0, 100.0)
            val color = when {
                percent >= 85.0 -> R.attr.danger
                percent >= 65.0 -> R.attr.warning
                else -> R.attr.emerald_bright
            }
            val mount = disk.mountpoint.trimEnd('\\', '/')
            card.findViewById<TextView>(R.id.diskIcon).text = mount.ifBlank { "?" }
            card.findViewById<TextView>(R.id.diskLabel).text =
                disk.label.ifBlank { mount.ifBlank { getString(R.string.disk_fallback) } }
            card.findViewById<TextView>(R.id.diskSub).text = disk.fstype.ifBlank { getString(R.string.disk_fallback) }
            card.findViewById<View>(R.id.diskRemovable).visibility =
                if (disk.removable) View.VISIBLE else View.GONE
            card.findViewById<TextView>(R.id.diskPercent).apply {
                text = Fmt.percent(percent, 0)
                setTextColor(themeColor(color))
            }
            card.findViewById<ProgressBar>(R.id.diskBar).let { bar ->
                setBarLevel(bar, percent, emeraldBase = true)
            }
            card.findViewById<TextView>(R.id.diskUsed).text = Fmt.bytes(disk.used)
            card.findViewById<TextView>(R.id.diskFree).text = Fmt.bytes(disk.free)
            card.findViewById<TextView>(R.id.diskTotal).text = Fmt.bytes(disk.total)
            disksContainer.addView(card)
        }
        disksSummary.text =
            getString(R.string.disks_summary, Fmt.bytes(total), Fmt.bytes(used), Fmt.bytes(free))
    }

    // ================================================================ REMOTE ===
    private fun resetRemoteUi() {
        remoteScreen.clearFrame()?.recycle()
        lastRemoteDims = ""
        lastRemoteX = 0.5f
        lastRemoteY = 0.5f
        remoteFrameInfo.text = ""
        remoteFrameInfo.visibility = View.GONE
        remoteMonitorSeq++
        remoteMonitors = emptyList()
        remoteMonitorIndex = null
        remoteMonitor.visibility = View.GONE
        hideMonitorDialog()
        setRemoteStatus(getString(R.string.status_offline), R.attr.text_secondary)
    }

    // ------------------------------------------------- remote: fullscreen mode

    private fun isLandscape(): Boolean =
        resources.configuration.orientation == Configuration.ORIENTATION_LANDSCAPE

    /** True while the Remote screen should fill the whole phone screen. */
    private fun isRemoteFullscreenActive(): Boolean =
        loggedIn && appVisible && currentTab == TAB_REMOTE && (remoteFullscreen || isLandscape())

    /** Keeps the screen on in Remote and hides/shows system bars + app chrome. */
    private fun applyRemoteMode() {
        if (!::remoteView.isInitialized) return
        val onRemote = loggedIn && appVisible && currentTab == TAB_REMOTE
        if (!onRemote) remoteFullscreen = false
        val fullscreen = isRemoteFullscreenActive()
        if (onRemote) {
            window.addFlags(WindowManager.LayoutParams.FLAG_KEEP_SCREEN_ON)
        } else {
            window.clearFlags(WindowManager.LayoutParams.FLAG_KEEP_SCREEN_ON)
        }
        applyImmersive(fullscreen)
        mainHeader.visibility = if (fullscreen) View.GONE else View.VISIBLE
        bottomNav.visibility = if (fullscreen) View.GONE else View.VISIBLE
        val side = if (fullscreen) 0 else dp(14)
        remoteContent.setPadding(side, if (fullscreen) 0 else dp(12), side, if (fullscreen) 0 else dp(24))
        remoteContent.gravity = if (fullscreen) Gravity.CENTER_VERTICAL else Gravity.TOP
        val chrome = if (fullscreen) View.GONE else View.VISIBLE
        remoteHeader.visibility = chrome
        remoteHint.visibility = chrome
        remoteTextRow.visibility = chrome
        remoteQuickCard.visibility = chrome
        remoteShortcutsCard.visibility = chrome
        remoteNote.visibility = chrome
        // ScrollView measures its child with an unbounded height, so in
        // fullscreen pin the content to the visible viewport height. The
        // layout listener below keeps it in sync across rotations.
        val viewport = remoteView.height
        val contentParams = remoteContent.layoutParams as? ViewGroup.LayoutParams
        if (contentParams != null) {
            contentParams.height = when {
                !fullscreen -> ViewGroup.LayoutParams.WRAP_CONTENT
                viewport > 0 -> viewport
                else -> ViewGroup.LayoutParams.MATCH_PARENT
            }
            remoteContent.layoutParams = contentParams
        }
        val cardParams = remoteScreenCard.layoutParams as? ViewGroup.LayoutParams
        if (cardParams != null) {
            cardParams.height = if (fullscreen) ViewGroup.LayoutParams.MATCH_PARENT else ViewGroup.LayoutParams.WRAP_CONTENT
            remoteScreenCard.layoutParams = cardParams
        }
        val holderParams = remoteScreenHolder.layoutParams as? ViewGroup.MarginLayoutParams
        val screenParams = remoteScreen.layoutParams as? ViewGroup.LayoutParams
        if (fullscreen) {
            remoteScreenCard.setBackgroundColor(Color.TRANSPARENT)
            remoteScreenCard.setPadding(0, 0, 0, 0)
            holderParams?.height = ViewGroup.LayoutParams.MATCH_PARENT
            holderParams?.topMargin = 0
            screenParams?.height = ViewGroup.LayoutParams.MATCH_PARENT
            remoteExitFullscreen.visibility = View.VISIBLE
        } else {
            remoteScreenCard.setBackgroundResource(R.drawable.bg_card)
            val pad = dp(12)
            remoteScreenCard.setPadding(pad, pad, pad, pad)
            holderParams?.height = ViewGroup.LayoutParams.WRAP_CONTENT
            holderParams?.topMargin = dp(10)
            screenParams?.height = ViewGroup.LayoutParams.WRAP_CONTENT
            remoteExitFullscreen.visibility = View.GONE
        }
        if (holderParams != null) remoteScreenHolder.layoutParams = holderParams
        if (screenParams != null) remoteScreen.layoutParams = screenParams
        remoteScreen.fillParentHeight = fullscreen
        remoteScreen.requestLayout()
        if (!onRemote) hideMonitorDialog()
    }

    private fun applyImmersive(immersive: Boolean) {
        if (remoteImmersive == immersive) return
        remoteImmersive = immersive
        if (Build.VERSION.SDK_INT >= 30) {
            val controller = window.insetsController
            if (immersive) {
                window.setDecorFitsSystemWindows(false)
                controller?.systemBarsBehavior =
                    WindowInsetsController.BEHAVIOR_SHOW_TRANSIENT_BARS_BY_SWIPE
                controller?.hide(WindowInsets.Type.systemBars())
            } else {
                controller?.show(WindowInsets.Type.systemBars())
            }
        } else {
            @Suppress("DEPRECATION")
            window.decorView.systemUiVisibility = if (immersive) {
                View.SYSTEM_UI_FLAG_IMMERSIVE_STICKY or
                    View.SYSTEM_UI_FLAG_LAYOUT_STABLE or
                    View.SYSTEM_UI_FLAG_LAYOUT_HIDE_NAVIGATION or
                    View.SYSTEM_UI_FLAG_LAYOUT_FULLSCREEN or
                    View.SYSTEM_UI_FLAG_HIDE_NAVIGATION or
                    View.SYSTEM_UI_FLAG_FULLSCREEN
            } else {
                View.SYSTEM_UI_FLAG_LAYOUT_STABLE or
                    View.SYSTEM_UI_FLAG_LAYOUT_FULLSCREEN or
                    View.SYSTEM_UI_FLAG_LAYOUT_HIDE_NAVIGATION
            }
        }
    }

    private fun enterRemoteFullscreen() {
        if (!loggedIn || currentTab != TAB_REMOTE) return
        remoteFullscreen = true
        if (!isLandscape()) {
            requestedOrientation = ActivityInfo.SCREEN_ORIENTATION_SENSOR_LANDSCAPE
        }
        applyRemoteMode()
    }

    private fun exitRemoteFullscreen() {
        remoteFullscreen = false
        if (isLandscape()) {
            // Hold the phone in portrait until the user taps fullscreen again.
            // Clearing to UNSPECIFIED here would immediately rotate back into
            // landscape fullscreen while the phone is still held sideways.
            requestedOrientation = ActivityInfo.SCREEN_ORIENTATION_PORTRAIT
        } else {
            requestedOrientation = ActivityInfo.SCREEN_ORIENTATION_UNSPECIFIED
        }
        applyRemoteMode()
    }

    /** Leaving the Remote tab ends fullscreen mode and restores the bars. */
    private fun leaveRemoteTab() {
        stopRemote()
        remoteFullscreen = false
        requestedOrientation = ActivityInfo.SCREEN_ORIENTATION_UNSPECIFIED
        hideMonitorDialog()
        applyRemoteMode()
    }

    // ------------------------------------------------- remote: monitor picker

    private fun currentRemoteMonitor(): MonitorInfo? {
        val list = remoteMonitors
        if (list.isEmpty()) return null
        return list.firstOrNull { it.index == remoteMonitorIndex }
            ?: list.firstOrNull { it.primary }
            ?: list.firstOrNull()
    }

    private fun monitorName(monitor: MonitorInfo): String =
        getString(R.string.remote_monitor_name, monitor.index + 1)

    private fun loadMonitors(client: ApiClient) {
        val seq = ++remoteMonitorSeq
        client.getMonitors(object : ApiCallback<MonitorList> {
            override fun onSuccess(value: MonitorList) {
                runOnUiThread {
                    if (isFinishing || isDestroyed) return@runOnUiThread
                    if (api !== client || !loggedIn || seq != remoteMonitorSeq) return@runOnUiThread
                    remoteMonitors = value.monitors
                    val selected = remoteMonitorIndex
                    if (selected != null && value.monitors.none { it.index == selected }) {
                        remoteMonitorIndex = null
                        if (remoteWanted && currentTab == TAB_REMOTE) restartRemote()
                    }
                    renderRemoteMonitorChip()
                }
            }

            override fun onError(error: ApiException) {
                runOnUiThread {
                    if (isFinishing || isDestroyed) return@runOnUiThread
                    if (api !== client || !loggedIn || seq != remoteMonitorSeq) return@runOnUiThread
                    if (error.isUnauthorized) {
                        handleUnauthorized(getString(R.string.session_expired))
                        return@runOnUiThread
                    }
                    renderRemoteMonitorChip()
                    // Agents before 1.6.0 have no /api/monitors: keep the single-screen UI.
                    if (error.code != 404 && remoteMonitors.isEmpty()) {
                        toast(getString(R.string.remote_monitor_cant_load, filesErrorText(error, upload = false)))
                    }
                }
            }
        })
    }

    private fun renderRemoteMonitorChip() {
        val current = currentRemoteMonitor()
        if (remoteMonitors.size <= 1 || current == null) {
            remoteMonitor.visibility = View.GONE
            return
        }
        val text = monitorName(current)
        remoteMonitor.text = text
        remoteMonitor.contentDescription = text
        remoteMonitor.visibility = View.VISIBLE
    }

    private fun showMonitorDialog() {
        if (remoteMonitors.size <= 1) return
        monitorOptions.removeAllViews()
        val inflater = LayoutInflater.from(this)
        val selected = currentRemoteMonitor()?.index
        for (monitor in remoteMonitors) {
            val row = inflater.inflate(R.layout.item_root, monitorOptions, false)
            row.findViewById<TextView>(R.id.rootName).text = monitorName(monitor)
            val tag = if (monitor.primary) {
                getString(R.string.remote_monitor_primary)
            } else {
                "${monitor.x}, ${monitor.y}"
            }
            row.findViewById<TextView>(R.id.rootSub).text =
                getString(R.string.remote_monitor_row_sub, monitor.width, monitor.height, tag)
            row.findViewById<ImageView>(R.id.rootIcon).setImageResource(R.drawable.ic_monitor)
            row.setBackgroundResource(
                if (monitor.index == selected) R.drawable.bg_chip_selected else R.drawable.bg_card_ripple
            )
            row.setOnClickListener {
                val changed = monitor.index != selected
                remoteMonitorIndex = monitor.index
                hideMonitorDialog()
                renderRemoteMonitorChip()
                if (changed) restartRemote()
            }
            monitorOptions.addView(row)
        }
        monitorOverlay.visibility = View.VISIBLE
    }

    private fun hideMonitorDialog() {
        if (::monitorOverlay.isInitialized) monitorOverlay.visibility = View.GONE
    }

    private fun setRemoteStatus(text: String, colorRes: Int) {
        remoteStatus.text = text
        remoteStatus.setTextColor(themeColor(colorRes))
        remoteLiveDot.setBackgroundResource(
            when (colorRes) {
                R.attr.primary -> R.drawable.bg_dot_online
                R.attr.warning -> R.drawable.bg_dot_idle
                else -> R.drawable.bg_dot_offline
            }
        )
    }

    private fun startRemote() {
        if (!loggedIn || !appVisible || currentTab != TAB_REMOTE) return
        if (remoteSession != null) return
        val client = api ?: return
        remoteWanted = true
        handler.removeCallbacks(remoteRetryRunnable)
        lastRemoteDims = ""
        remoteFrameInfo.text = ""
        remoteFrameInfo.visibility = View.GONE
        setRemoteStatus(getString(R.string.remote_connecting), R.attr.text_secondary)

        // The router runs without network I/O; refresh the display list in the background.
        loadMonitors(client)
        renderRemoteMonitorChip()
        applyRemoteMode()

        val session = RemoteSession(
            baseUrl = client.baseUrl,
            token = client.token,
            client = ApiClient.httpClient,
            monitor = remoteMonitorIndex,
            listener = object : RemoteSession.Listener {
                override fun onScreenOpen(session: RemoteSession) {
                    if (remoteSession !== session) return
                    setRemoteStatus(getString(R.string.remote_streaming), R.attr.primary)
                }

                override fun onScreenFrame(session: RemoteSession, bitmap: android.graphics.Bitmap) {
                    if (remoteSession !== session) {
                        session.release(bitmap)
                        return
                    }
                    val old = remoteScreen.swapFrame(bitmap)
                    old?.let { session.release(it) }
                    val dims = "${bitmap.width}×${bitmap.height}"
                    if (dims != lastRemoteDims) {
                        lastRemoteDims = dims
                        remoteFrameInfo.text = getString(R.string.remote_frame_info, dims)
                        remoteFrameInfo.visibility = View.VISIBLE
                        setRemoteStatus(getString(R.string.remote_connected_dims), R.attr.primary)
                    }
                }

                override fun onScreenClosed(session: RemoteSession, code: Int, reason: String?) {
                    session.close()
                    if (remoteSession !== session) return
                    remoteSession = null
                    remoteScreen.clearFrame()?.let { session.release(it) }
                    lastRemoteDims = ""
                    remoteFrameInfo.text = ""
                    remoteFrameInfo.visibility = View.GONE
                    if (code == 4401 || code == 401 || code == 403) {
                        remoteWanted = false
                        handleUnauthorized(getString(R.string.session_expired))
                        return
                    }
                    setRemoteStatus(getString(R.string.remote_lost), R.attr.warning)
                    if (remoteWanted && loggedIn && appVisible && currentTab == TAB_REMOTE) {
                        handler.removeCallbacks(remoteRetryRunnable)
                        handler.postDelayed(remoteRetryRunnable, REMOTE_RETRY_MS)
                    }
                }
            }
        )
        remoteSession = session
        session.connect()
    }

    private fun stopRemote() {
        remoteWanted = false
        handler.removeCallbacks(remoteRetryRunnable)
        val session = remoteSession
        remoteSession = null
        if (session != null) {
            session.close()
            remoteScreen.clearFrame()?.let { session.release(it) }
        } else {
            remoteScreen.clearFrame()?.recycle()
        }
        lastRemoteDims = ""
        if (::remoteFrameInfo.isInitialized) {
            remoteFrameInfo.text = ""
            remoteFrameInfo.visibility = View.GONE
        }
        if (::remoteStatus.isInitialized) setRemoteStatus(getString(R.string.status_offline), R.attr.text_secondary)
    }

    private fun restartRemote() {
        stopRemote()
        if (loggedIn && appVisible && currentTab == TAB_REMOTE) startRemote()
    }

    private fun sendRemote(command: JSONObject, notify: Boolean = false) {
        val session = remoteSession
        if (session == null || !session.isOpen()) {
            if (notify) {
                val now = SystemClock.elapsedRealtime()
                if (now - lastRemoteHintAt > 2500L) {
                    lastRemoteHintAt = now
                    toast(getString(R.string.remote_not_ready))
                }
            }
            return
        }
        session.send(command)
    }

    private fun clickAt(x: Float, y: Float, button: String, clicks: Int) {
        if (button == "left" && clicks == 1) {
            lastRemoteX = x
            lastRemoteY = y
        }
        sendRemote(
            JSONObject()
                .put("type", "click")
                .put("x", x.toDouble())
                .put("y", y.toDouble())
                .put("button", button)
                .put("clicks", clicks)
        )
    }

    private fun sendKey(key: String) {
        sendRemote(JSONObject().put("type", "key").put("key", key), notify = true)
    }

    private fun sendHotkey(vararg keys: String) {
        val array = JSONArray()
        for (key in keys) array.put(key)
        sendRemote(JSONObject().put("type", "hotkey").put("keys", array), notify = true)
    }

    private fun sendText(text: String) {
        sendRemote(JSONObject().put("type", "text").put("text", text), notify = true)
    }

    private fun submitRemoteText() {
        val text = remoteTextInput.text.toString()
        if (text.isEmpty()) return
        sendText(text)
        remoteTextInput.setText("")
    }

    private fun showKeyboardDialog() {
        keyboardInput.setText("")
        keyboardOverlay.visibility = View.VISIBLE
        keyboardInput.post {
            keyboardInput.requestFocus()
            val imm = getSystemService(INPUT_METHOD_SERVICE) as? InputMethodManager
            imm?.showSoftInput(keyboardInput, InputMethodManager.SHOW_IMPLICIT)
        }
    }

    private fun hideKeyboardDialog() {
        if (!::keyboardOverlay.isInitialized) return
        hideKeyboard(keyboardInput)
        keyboardInput.setText("")
        keyboardOverlay.visibility = View.GONE
    }

    private fun submitKeyboardDialog() {
        val text = keyboardInput.text.toString()
        if (text.isEmpty()) return
        sendText(text)
        hideKeyboardDialog()
    }

    // =============================================================== TERMINAL ===
    private fun normalizeTermShell(raw: String?): String =
        if (raw == SHELL_CMD) SHELL_CMD else SHELL_POWERSHELL

    private fun termShellName(shell: String): String =
        if (shell == SHELL_CMD) "CMD" else "PowerShell"

    private fun termPrompt(shell: String): String = if (shell == SHELL_CMD) "C:\\>" else "PS>"

    private fun resetTerminal() {
        termGeneration += 1
        handler.removeCallbacks(termPollRunnable)
        termPhase = TERM_PHASE_IDLE
        termOffset = 0L
        termPolling = false
        termPollFailures = 0
        termAutoScroll = true
        termTranscript.clear()
        termInput.setText("")
        termAddWelcome()
        updateTermShellChips()
        updateTermControls()
        setTermStatus(getString(R.string.term_ready_shell, termShellName(termShell)), R.attr.text_secondary)
        renderTerminal()
    }

    private fun termAddWelcome() {
        termAppend("PC Remote Terminal\n", R.attr.primary, bold = true)
        termAppend(getString(R.string.term_welcome_1), R.attr.text_muted)
        termAppend(getString(R.string.term_welcome_2), R.attr.text_muted)
        termAppend(getString(R.string.term_welcome_3), R.attr.text_muted)
    }

    private fun setTermStatus(text: String, colorRes: Int) {
        termStatus.text = text
        termStatus.setTextColor(themeColor(colorRes))
    }

    private fun termSetPhase(phase: Int) {
        termPhase = phase
        updateTermControls()
    }

    private fun updateTermControls() {
        val busy = termPhase != TERM_PHASE_IDLE
        when (termPhase) {
            TERM_PHASE_SENDING -> {
                termSend.text = "…"
                termSend.setBackgroundResource(R.drawable.bg_button_surface)
                termSend.setTextColor(themeColor(R.attr.text_secondary))
                termSend.isEnabled = false
                termSend.alpha = 0.7f
            }

            TERM_PHASE_RUNNING -> {
                termSend.text = getString(R.string.stop)
                termSend.setBackgroundResource(R.drawable.bg_button_danger)
                termSend.setTextColor(themeColor(R.attr.white))
                termSend.isEnabled = true
                termSend.alpha = 1f
            }

            TERM_PHASE_STOPPING -> {
                termSend.text = getString(R.string.stopping)
                termSend.setBackgroundResource(R.drawable.bg_button_danger)
                termSend.setTextColor(themeColor(R.attr.white))
                termSend.isEnabled = false
                termSend.alpha = 0.55f
            }

            else -> {
                termSend.text = getString(R.string.send)
                termSend.setBackgroundResource(R.drawable.bg_button_primary)
                termSend.setTextColor(themeColor(R.attr.on_accent))
                termSend.isEnabled = true
                termSend.alpha = 1f
            }
        }
        termShellPowerShell.alpha = if (busy) 0.5f else 1f
        termShellCmd.alpha = if (busy) 0.5f else 1f
        termClear.alpha = if (busy) 0.5f else 1f
        termStop.visibility = if (busy) View.VISIBLE else View.GONE
        termStop.isEnabled = termPhase == TERM_PHASE_RUNNING
        termStop.alpha = if (termPhase == TERM_PHASE_RUNNING) 1f else 0.55f
    }

    private fun updateTermShellChips() {
        val ps = termShell == SHELL_POWERSHELL
        styleShellChip(termShellPowerShell, ps)
        styleShellChip(termShellCmd, !ps)
        termSaved.text = getString(R.string.term_saved, termShellName(termShell))
    }

    private fun styleShellChip(chip: TextView, selected: Boolean) {
        chip.setBackgroundResource(if (selected) R.drawable.bg_chip_selected else R.drawable.bg_chip)
        chip.setTextColor(themeColor(if (selected) R.attr.primary else R.attr.text_secondary))
        chip.typeface = resources.getFont(if (selected) R.font.cairo_bold else R.font.cairo_regular)
    }

    private fun renderTerminal() {
        if (!::termOutput.isInitialized) return
        termOutput.setText(termTranscript, TextView.BufferType.SPANNABLE)
        if (termAutoScroll) {
            termScroll.post { termScroll.fullScroll(View.FOCUS_DOWN) }
        }
    }

    private fun termAppend(text: String, colorRes: Int, bold: Boolean = false) {
        if (text.isEmpty()) return
        val start = termTranscript.length
        termTranscript.append(text)
        val end = termTranscript.length
        termTranscript.setSpan(
            ForegroundColorSpan(themeColor(colorRes)), start, end, Spanned.SPAN_EXCLUSIVE_EXCLUSIVE
        )
        if (bold) {
            termTranscript.setSpan(StyleSpan(Typeface.BOLD), start, end, Spanned.SPAN_EXCLUSIVE_EXCLUSIVE)
        }
        termTrimTranscript()
    }

    private fun termTrimTranscript() {
        val length = termTranscript.length
        if (length <= TERM_TRANSCRIPT_MAX) return
        val newline = termTranscript.indexOf("\n", length - TERM_TRANSCRIPT_KEEP)
        var cut = if (newline >= 0) newline + 1 else length - TERM_TRANSCRIPT_KEEP
        if (cut > 0 && cut < termTranscript.length && Character.isLowSurrogate(termTranscript[cut])) {
            cut -= 1
        }
        termTranscript.delete(0, cut)
    }

    private fun termEnsureNewline() {
        if (termTranscript.isNotEmpty() && termTranscript[termTranscript.length - 1] != '\n') {
            termAppend("\n", R.attr.text_primary)
        }
    }

    private fun termAppendCommand(shell: String, command: String) {
        termEnsureNewline()
        termAppend(termPrompt(shell) + " ", R.attr.primary, bold = true)
        val normalized = command.replace("\r\n", "\n").replace('\r', '\n')
        termAppend("$normalized\n", R.attr.text_primary, bold = true)
    }

    private fun termErrorMessage(error: ApiException): String = when (error.code) {
        0 -> getString(R.string.term_err_unreachable)
        422 -> error.message?.takeIf { it.isNotBlank() } ?: getString(R.string.term_err_invalid)
        503 -> getString(R.string.term_err_unavailable)
        else -> getString(R.string.error_agent_rejected, error.code, error.message.orEmpty())
    }

    private fun setTermShell(shell: String) {
        val normalized = normalizeTermShell(shell)
        if (termPhase != TERM_PHASE_IDLE) {
            toast(getString(R.string.term_busy_shell))
            return
        }
        if (normalized == termShell) return
        termShell = normalized
        prefs.edit().putString(KEY_TERM_SHELL, normalized).apply()
        updateTermShellChips()
        termEnsureNewline()
        termAppend(getString(R.string.term_switched, termShellName(normalized)), R.attr.text_muted)
        setTermStatus(getString(R.string.term_ready_shell, termShellName(normalized)), R.attr.text_secondary)
        renderTerminal()
    }

    private fun termClearTranscript() {
        if (termPhase != TERM_PHASE_IDLE) {
            toast(getString(R.string.term_clear_busy))
            return
        }
        termTranscript.clear()
        termAutoScroll = true
        termAddWelcome()
        renderTerminal()
    }

    private fun termOnSendButton() {
        when (termPhase) {
            TERM_PHASE_RUNNING -> termCancel()
            TERM_PHASE_IDLE -> termStartCommand()
        }
    }

    private fun termStartCommand() {
        if (!loggedIn || termPhase != TERM_PHASE_IDLE) return
        val client = api ?: return
        val raw = termInput.text.toString()
        val command = raw.trimEnd('\r', '\n')
        if (command.isBlank()) {
            toast(getString(R.string.term_enter_command))
            return
        }
        if (command.length > TERM_MAX_COMMAND_CHARS) {
            toast(getString(R.string.term_too_long))
            return
        }
        val shell = termShell
        val generation = termGeneration
        termOffset = 0L
        termPollFailures = 0
        termAutoScroll = true
        termSetPhase(TERM_PHASE_SENDING)
        setTermStatus(getString(R.string.term_sending), R.attr.text_secondary)
        hideKeyboard(termInput)

        client.terminalExec(shell, command, object : ApiCallback<TerminalExecResult> {
            override fun onSuccess(value: TerminalExecResult) {
                runOnUiThread {
                    if (isFinishing || isDestroyed) return@runOnUiThread
                    if (api !== client || !loggedIn) return@runOnUiThread
                    if (generation != termGeneration || shell != termShell) return@runOnUiThread
                    // Clear the input unless the user already started typing the next command.
                    if (termInput.text.toString() == raw) termInput.setText("")
                    termAppendCommand(shell, command)
                    if (value.dryRun) {
                        termAppend(
                            getString(R.string.term_dry_run, value.message ?: getString(R.string.term_dry_run_default)),
                            R.attr.warning
                        )
                        termSetPhase(TERM_PHASE_IDLE)
                        setTermStatus(getString(R.string.term_dry_run_status), R.attr.warning)
                        renderTerminal()
                    } else if (value.ok && value.running) {
                        termSetPhase(TERM_PHASE_RUNNING)
                        setTermStatus(getString(R.string.term_running), R.attr.cyan)
                        renderTerminal()
                        scheduleTermPoll(TERM_FIRST_POLL_MS)
                    } else {
                        termSetPhase(TERM_PHASE_IDLE)
                        setTermStatus(getString(R.string.term_sent), R.attr.text_secondary)
                        renderTerminal()
                    }
                }
            }

            override fun onError(error: ApiException) {
                runOnUiThread {
                    if (isFinishing || isDestroyed) return@runOnUiThread
                    if (api !== client || !loggedIn) return@runOnUiThread
                    if (generation != termGeneration || shell != termShell) return@runOnUiThread
                    if (error.isUnauthorized) {
                        termSetPhase(TERM_PHASE_IDLE)
                        handleUnauthorized(getString(R.string.session_expired))
                        return@runOnUiThread
                    }
                    if (error.code == 409) {
                        // A command from an earlier app session is still running on this shell.
                        termSetPhase(TERM_PHASE_RUNNING)
                        termEnsureNewline()
                        termAppend(
                            getString(R.string.term_other_running, termShellName(shell)),
                            R.attr.warning
                        )
                        setTermStatus(getString(R.string.term_other_running_status), R.attr.cyan)
                        renderTerminal()
                        scheduleTermPoll(TERM_FIRST_POLL_MS)
                        return@runOnUiThread
                    }
                    termSetPhase(TERM_PHASE_IDLE)
                    termEnsureNewline()
                    termAppend(getString(R.string.term_send_failed, termErrorMessage(error)), R.attr.danger)
                    setTermStatus(getString(R.string.term_send_failed_status), R.attr.danger)
                    renderTerminal()
                }
            }
        })
    }

    private fun termCancel() {
        if (termPhase != TERM_PHASE_RUNNING) return
        val client = api ?: return
        val shell = termShell
        val generation = termGeneration
        termSetPhase(TERM_PHASE_STOPPING)
        setTermStatus(getString(R.string.term_stopping_status), R.attr.warning)
        client.terminalCancel(shell, object : ApiCallback<Boolean> {
            override fun onSuccess(value: Boolean) {
                runOnUiThread {
                    if (isFinishing || isDestroyed) return@runOnUiThread
                    if (api !== client || !loggedIn) return@runOnUiThread
                    if (generation != termGeneration || shell != termShell) return@runOnUiThread
                    if (termPhase == TERM_PHASE_STOPPING) scheduleTermPoll(TERM_FAST_POLL_MS)
                }
            }

            override fun onError(error: ApiException) {
                runOnUiThread {
                    if (isFinishing || isDestroyed) return@runOnUiThread
                    if (api !== client || !loggedIn) return@runOnUiThread
                    if (generation != termGeneration || shell != termShell) return@runOnUiThread
                    if (error.isUnauthorized) {
                        termSetPhase(TERM_PHASE_IDLE)
                        handleUnauthorized(getString(R.string.session_expired))
                        return@runOnUiThread
                    }
                    if (termPhase == TERM_PHASE_STOPPING) {
                        termSetPhase(TERM_PHASE_RUNNING)
                        setTermStatus(getString(R.string.term_running), R.attr.cyan)
                        toast(getString(R.string.term_cancel_failed, termErrorMessage(error)))
                        scheduleTermPoll(TERM_POLL_MS)
                    }
                }
            }
        })
    }

    private fun scheduleTermPoll(delayMs: Long) {
        handler.removeCallbacks(termPollRunnable)
        if (!loggedIn || !appVisible || currentTab != TAB_TERMINAL) return
        if (termPhase != TERM_PHASE_RUNNING && termPhase != TERM_PHASE_STOPPING) return
        handler.postDelayed(termPollRunnable, delayMs)
    }

    /** Re-attaches the terminal poll loop after the activity/tab became visible again. */
    private fun termResume() {
        if (!loggedIn || !appVisible || currentTab != TAB_TERMINAL) return
        if (termPhase != TERM_PHASE_RUNNING && termPhase != TERM_PHASE_STOPPING) return
        handler.removeCallbacks(termPollRunnable)
        handler.post(termPollRunnable)
    }

    private fun termPollTick() {
        if (!loggedIn || !appVisible || currentTab != TAB_TERMINAL) return
        if (termPhase != TERM_PHASE_RUNNING && termPhase != TERM_PHASE_STOPPING) return
        if (termPolling) return
        val client = api ?: return
        val shell = termShell
        val generation = termGeneration
        val offset = termOffset
        termPolling = true
        client.terminalPoll(shell, offset, object : ApiCallback<TerminalPollResult> {
            override fun onSuccess(value: TerminalPollResult) {
                runOnUiThread {
                    termPolling = false
                    if (isFinishing || isDestroyed) return@runOnUiThread
                    if (api !== client || !loggedIn) return@runOnUiThread
                    if (generation != termGeneration || shell != termShell) {
                        scheduleTermPoll(TERM_POLL_MS)
                        return@runOnUiThread
                    }
                    handleTermPoll(value)
                }
            }

            override fun onError(error: ApiException) {
                runOnUiThread {
                    termPolling = false
                    if (isFinishing || isDestroyed) return@runOnUiThread
                    if (api !== client || !loggedIn) return@runOnUiThread
                    if (generation != termGeneration || shell != termShell) {
                        scheduleTermPoll(TERM_POLL_MS)
                        return@runOnUiThread
                    }
                    if (error.isUnauthorized) {
                        termSetPhase(TERM_PHASE_IDLE)
                        handleUnauthorized(getString(R.string.session_expired))
                        return@runOnUiThread
                    }
                    termPollFailures += 1
                    if (termPollFailures >= TERM_MAX_POLL_FAILURES) {
                        termSetPhase(TERM_PHASE_IDLE)
                        termEnsureNewline()
                        termAppend(getString(R.string.term_poll_failed, termErrorMessage(error)), R.attr.danger)
                        setTermStatus(getString(R.string.term_poll_failed_status), R.attr.danger)
                        renderTerminal()
                    } else {
                        scheduleTermPoll(TERM_POLL_RETRY_MS)
                    }
                }
            }
        })
    }

    private fun handleTermPoll(value: TerminalPollResult) {
        termPollFailures = 0
        termOffset = value.next
        val hasOutput = value.output.isNotEmpty()
        if (hasOutput) termAppend(value.output, R.attr.text_primary)
        if (value.running) {
            if (termPhase == TERM_PHASE_STOPPING) {
                setTermStatus(getString(R.string.term_stopping_status), R.attr.warning)
            } else {
                setTermStatus(getString(R.string.term_running), R.attr.cyan)
            }
            if (hasOutput) renderTerminal()
            scheduleTermPoll(TERM_POLL_MS)
            return
        }
        finishTermCommand(value)
    }

    private fun finishTermCommand(value: TerminalPollResult) {
        val shellName = termShellName(termShell)
        val statusText: String
        val statusColor: Int
        when {
            value.dryRun -> {
                termEnsureNewline()
                termAppend(
                    getString(R.string.term_dry_run, value.message ?: getString(R.string.term_dry_run_default)),
                    R.attr.warning
                )
                statusText = getString(R.string.term_dry_run_status)
                statusColor = R.attr.warning
            }

            value.timedOut -> {
                termEnsureNewline()
                termAppend(getString(R.string.term_timeout), R.attr.danger)
                statusText = getString(R.string.term_timeout_status)
                statusColor = R.attr.danger
            }

            value.cancelled -> {
                termEnsureNewline()
                termAppend(getString(R.string.term_cancelled), R.attr.warning)
                statusText = getString(R.string.term_cancelled_status)
                statusColor = R.attr.warning
            }

            !value.message.isNullOrBlank() -> {
                termEnsureNewline()
                termAppend("[x] ${value.message}\n", R.attr.danger)
                statusText = getString(R.string.term_start_failed_status, shellName)
                statusColor = R.attr.danger
            }

            value.exitCode != null && value.exitCode != 0 -> {
                termEnsureNewline()
                termAppend(getString(R.string.term_exit_code, value.exitCode), R.attr.warning)
                statusText = getString(R.string.term_exit_status, value.exitCode)
                statusColor = R.attr.warning
            }

            !value.alive -> {
                termEnsureNewline()
                termAppend(getString(R.string.term_session_ended), R.attr.text_muted)
                statusText = getString(R.string.term_session_ended_status)
                statusColor = R.attr.primary
            }

            value.exitCode != null -> {
                statusText = getString(R.string.term_done_code, value.exitCode)
                statusColor = R.attr.primary
            }

            else -> {
                statusText = getString(R.string.term_done)
                statusColor = R.attr.primary
            }
        }
        if (value.truncated) {
            termEnsureNewline()
            termAppend(getString(R.string.term_truncated), R.attr.warning)
        }
        termSetPhase(TERM_PHASE_IDLE)
        setTermStatus(statusText, statusColor)
        renderTerminal()
    }

    // ========================================================== TOOLS: SHELL ===
    private fun resetTools() {
        cancelActiveTransfer(showToast = false)
        toolsSection = TOOLS_FILES
        resetFiles()
        resetClipboard()
        applyToolsSection()
    }

    private fun applyToolsSection() {
        val files = toolsSection == TOOLS_FILES
        styleToolsTab(toolsTabFiles, toolsTabFilesIcon, toolsTabFilesLabel, files)
        styleToolsTab(toolsTabClipboard, toolsTabClipboardIcon, toolsTabClipboardLabel, !files)
        filesView.visibility = if (files) View.VISIBLE else View.GONE
        clipboardView.visibility = if (files) View.GONE else View.VISIBLE
    }

    private fun styleToolsTab(chip: View, icon: ImageView, label: TextView, selected: Boolean) {
        chip.setBackgroundResource(if (selected) R.drawable.bg_chip_selected else R.drawable.bg_chip)
        val color = themeColor(if (selected) R.attr.primary else R.attr.text_secondary)
        icon.imageTintList = ColorStateList.valueOf(color)
        label.setTextColor(color)
        label.typeface = resources.getFont(if (selected) R.font.cairo_bold else R.font.cairo_regular)
    }

    private fun setToolsSection(section: Int) {
        if (section == toolsSection) return
        toolsSection = section
        applyToolsSection()
        if (section == TOOLS_FILES) {
            ensureFilesLoaded()
        } else {
            refreshPhoneClipboard()
            loadPcClipboard(silent = clipboardPc != null)
        }
    }

    /** Loads whatever the visible Tools section needs, without forcing a refresh. */
    private fun ensureToolsLoaded() {
        if (!loggedIn) return
        if (toolsSection == TOOLS_FILES) {
            ensureFilesLoaded()
        } else {
            refreshPhoneClipboard()
            loadPcClipboard(silent = clipboardPc != null)
        }
    }

    /** Re-tapping the Tools tab or the status pill refreshes the visible section. */
    private fun refreshTools() {
        if (!loggedIn) return
        if (toolsSection == TOOLS_FILES) {
            refreshFiles()
        } else {
            refreshPhoneClipboard()
            loadPcClipboard(silent = clipboardPc != null)
        }
    }

    /** Back on the Files section walks up one folder before leaving the tab. */
    private fun handleToolsBack(): Boolean {
        if (currentTab != TAB_TOOLS) return false
        if (toolsSection == TOOLS_FILES && filesMode == FILES_MODE_FOLDER && filesCurrentPath != null) {
            goUpFolder()
            return true
        }
        return false
    }

    // ========================================================== TOOLS: FILES ===
    private fun resetFiles() {
        filesRequestSeq++
        filesLoading = false
        filesMode = FILES_MODE_ROOTS
        filesRootsLoaded = false
        filesFolderLoaded = false
        filesDeleting = false
        filesMutating = false
        filesOpSeq++
        filesHome = ""
        filesRoots = emptyList()
        filesCurrentPath = null
        filesCurrentParent = null
        filesEntries = emptyList()
        filesSort = Sync.SORT_NAME
        filesQuery = ""
        pendingUploadDir = null
        pendingDownload = null
        closePreview()
        hideNameDialog()
        if (filesSearch.text.isNotEmpty()) filesSearch.setText("")
        updateFilesSortChips()
        setFilesFolderTools(false)
        fileAdapter?.submit(emptyList())
        filesRootsContainer.removeAllViews()
        filesRootsScroll.visibility = View.GONE
        filesList.visibility = View.GONE
        filesEmpty.visibility = View.GONE
        filesEmpty.text = getString(R.string.files_empty)
        filesLoadingView.visibility = View.GONE
        filesPath.text = getString(R.string.files_this_pc)
        filesSummary.text = ""
        setUpEnabled(false)
        hideTransferCard()
    }

    /** Search box and sort/new-folder toolbar are only useful inside a folder. */
    private fun setFilesFolderTools(visible: Boolean) {
        filesSearchRow.visibility = if (visible) View.VISIBLE else View.GONE
        filesToolbar.visibility = if (visible) View.VISIBLE else View.GONE
    }

    /** Re-renders the open folder from the cached listing (search + sort). */
    private fun applyFilesView() {
        if (filesMode != FILES_MODE_FOLDER || filesCurrentPath == null) return
        val visible = Sync.arrangeEntries(filesEntries, filesQuery, filesSort)
        fileAdapter?.submit(visible)
        val folders = filesEntries.count { it.isDir }
        val query = filesQuery.trim()
        filesSummary.text = if (query.isNotEmpty()) {
            getString(R.string.files_search_summary, visible.size, filesEntries.size)
        } else {
            getString(R.string.files_folder_summary, folders, filesEntries.size - folders)
        }
        if (filesEntries.isEmpty()) {
            filesEmpty.text = getString(R.string.files_empty)
            filesEmpty.visibility = View.VISIBLE
        } else if (visible.isEmpty()) {
            filesEmpty.text = getString(R.string.files_empty_search, query)
            filesEmpty.visibility = View.VISIBLE
        } else {
            filesEmpty.visibility = View.GONE
        }
    }

    private fun setFilesSort(sort: String) {
        if (filesSort == sort) return
        filesSort = sort
        updateFilesSortChips()
        applyFilesView()
    }

    private fun updateFilesSortChips() {
        val chips = listOf(
            filesSortName to Sync.SORT_NAME,
            filesSortSize to Sync.SORT_SIZE,
            filesSortDate to Sync.SORT_DATE
        )
        for ((view, value) in chips) {
            val selected = value == filesSort
            view.setBackgroundResource(if (selected) R.drawable.bg_chip_selected else R.drawable.bg_chip)
            view.setTextColor(themeColor(if (selected) R.attr.primary else R.attr.text_secondary))
            view.typeface = resources.getFont(if (selected) R.font.cairo_bold else R.font.cairo_regular)
        }
    }

    private fun setUpEnabled(enabled: Boolean) {
        filesUp.isEnabled = enabled
        filesUp.alpha = if (enabled) 1f else 0.35f
    }

    private fun ensureFilesLoaded() {
        if (!loggedIn) return
        if (filesMode == FILES_MODE_FOLDER && filesCurrentPath != null) {
            if (!filesFolderLoaded) openFolder(filesCurrentPath!!)
        } else if (!filesRootsLoaded) {
            loadRoots()
        }
    }

    private fun refreshFiles() {
        if (!loggedIn || filesLoading) return
        if (filesMode == FILES_MODE_FOLDER && filesCurrentPath != null) {
            openFolder(filesCurrentPath!!)
        } else {
            loadRoots()
        }
    }

    private fun loadRoots() {
        if (filesLoading || !loggedIn) return
        val client = api ?: return
        filesLoading = true
        val seq = ++filesRequestSeq
        filesLoadingView.visibility = View.VISIBLE
        filesEmpty.visibility = View.GONE
        if (!filesRootsLoaded) {
            filesPath.text = getString(R.string.files_this_pc)
            filesSummary.text = ""
            setUpEnabled(false)
        }
        client.getFileRoots(object : ApiCallback<FileRoots> {
            override fun onSuccess(value: FileRoots) {
                runOnUiThread {
                    if (isFinishing || isDestroyed) return@runOnUiThread
                    if (api !== client || !loggedIn || seq != filesRequestSeq) return@runOnUiThread
                    filesLoading = false
                    filesHome = value.home
                    filesRoots = value.roots
                    filesRootsLoaded = true
                    renderRoots()
                    setOnline(true)
                }
            }

            override fun onError(error: ApiException) {
                runOnUiThread {
                    if (isFinishing || isDestroyed) return@runOnUiThread
                    if (api !== client || !loggedIn || seq != filesRequestSeq) return@runOnUiThread
                    filesLoading = false
                    filesLoadingView.visibility = View.GONE
                    if (error.isUnauthorized) {
                        handleUnauthorized(getString(R.string.session_expired))
                        return@runOnUiThread
                    }
                    val message = filesErrorText(error, upload = false)
                    if (filesMode == FILES_MODE_ROOTS && filesRootsLoaded && filesRootsContainer.childCount > 0) {
                        // Keep the cached roots on screen and just report the failed refresh.
                        filesRootsScroll.visibility = View.VISIBLE
                        toast(getString(R.string.files_load_failed_toast, message))
                    } else {
                        filesMode = FILES_MODE_ROOTS
                        filesRootsScroll.visibility = View.GONE
                        filesList.visibility = View.GONE
                        filesEmpty.text = getString(R.string.files_roots_failed, message)
                        filesEmpty.visibility = View.VISIBLE
                        filesSummary.text = getString(R.string.files_load_failed_short)
                        filesPath.text = getString(R.string.files_this_pc)
                        setUpEnabled(false)
                    }
                }
            }
        })
    }

    private fun renderRoots() {
        filesMode = FILES_MODE_ROOTS
        filesFolderLoaded = false
        filesCurrentPath = null
        filesCurrentParent = null
        filesEntries = emptyList()
        filesQuery = ""
        if (filesSearch.text.isNotEmpty()) filesSearch.setText("")
        setFilesFolderTools(false)
        fileAdapter?.submit(emptyList())
        filesLoadingView.visibility = View.GONE
        filesList.visibility = View.GONE
        filesRootsScroll.visibility = View.VISIBLE
        filesEmpty.visibility = View.GONE
        filesPath.text = getString(R.string.files_this_pc)
        filesSummary.text = getString(R.string.files_roots_summary, filesRoots.size)
        setUpEnabled(false)
        filesRootsContainer.removeAllViews()
        val inflater = LayoutInflater.from(this)
        if (filesHome.isNotBlank()) {
            val home = filesHome
            val row = inflater.inflate(R.layout.item_root, filesRootsContainer, false)
            row.findViewById<TextView>(R.id.rootName).text = getString(R.string.files_home)
            row.findViewById<TextView>(R.id.rootSub).text = home
            row.findViewById<ImageView>(R.id.rootIcon).setImageResource(R.drawable.ic_folder)
            row.setOnClickListener { if (!filesLoading) openFolder(home) }
            filesRootsContainer.addView(row)
        }
        for (root in filesRoots) {
            val row = inflater.inflate(R.layout.item_root, filesRootsContainer, false)
            val fallback = if (root.letter.isNotBlank()) "${root.letter}:" else root.path
            row.findViewById<TextView>(R.id.rootName).text = root.name.ifBlank { fallback }
            val free = Fmt.bytes(root.free)
            val total = Fmt.bytes(root.total)
            row.findViewById<TextView>(R.id.rootSub).text = if (root.fstype.isNotBlank()) {
                getString(R.string.files_root_meta, root.fstype, free, total)
            } else {
                getString(R.string.files_root_meta_nofs, free, total)
            }
            row.findViewById<ImageView>(R.id.rootIcon)
                .setImageResource(if (root.removable) R.drawable.ic_disks else R.drawable.ic_folder)
            val path = root.path
            row.setOnClickListener { if (!filesLoading) openFolder(path) }
            filesRootsContainer.addView(row)
        }
    }

    private fun showRoots() {
        if (!loggedIn || filesLoading) return
        if (filesMode == FILES_MODE_ROOTS && !filesRootsLoaded) {
            loadRoots()
            return
        }
        // Show the cached roots immediately, then refresh them in the background.
        renderRoots()
        loadRoots()
    }

    private fun goUpFolder() {
        if (filesMode != FILES_MODE_FOLDER || filesLoading) return
        val parent = filesCurrentParent
        if (parent == null) showRoots() else openFolder(parent)
    }

    private fun openFolder(path: String) {
        if (filesLoading || !loggedIn) return
        val client = api ?: return
        filesLoading = true
        val seq = ++filesRequestSeq
        filesLoadingView.visibility = View.VISIBLE
        filesEmpty.visibility = View.GONE
        client.listFiles(path, object : ApiCallback<FileListing> {
            override fun onSuccess(value: FileListing) {
                runOnUiThread {
                    if (isFinishing || isDestroyed) return@runOnUiThread
                    if (api !== client || !loggedIn || seq != filesRequestSeq) return@runOnUiThread
                    filesLoading = false
                    renderListing(value)
                    setOnline(true)
                }
            }

            override fun onError(error: ApiException) {
                runOnUiThread {
                    if (isFinishing || isDestroyed) return@runOnUiThread
                    if (api !== client || !loggedIn || seq != filesRequestSeq) return@runOnUiThread
                    filesLoading = false
                    filesLoadingView.visibility = View.GONE
                    if (error.isUnauthorized) {
                        handleUnauthorized(getString(R.string.session_expired))
                        return@runOnUiThread
                    }
                    val message = filesErrorText(error, upload = false)
                    if (filesMode == FILES_MODE_FOLDER && filesCurrentPath != null) {
                        // Stay on the previous listing and just report the failure.
                        if (filesList.visibility == View.VISIBLE) {
                            filesEmpty.text = getString(R.string.files_empty)
                            filesEmpty.visibility = if (filesEntries.isEmpty()) View.VISIBLE else View.GONE
                        }
                        toast(getString(R.string.files_load_failed_toast, message))
                    } else {
                        filesRootsScroll.visibility = View.GONE
                        filesList.visibility = View.GONE
                        filesEmpty.text = getString(R.string.files_list_failed, message)
                        filesEmpty.visibility = View.VISIBLE
                        filesSummary.text = getString(R.string.files_load_failed_short)
                    }
                }
            }
        })
    }

    private fun reloadCurrentFolder() {
        val path = filesCurrentPath ?: return
        openFolder(path)
    }

    private fun renderListing(listing: FileListing) {
        val path = listing.path.ifBlank { filesCurrentPath.orEmpty() }
        val changed = filesMode != FILES_MODE_FOLDER || filesCurrentPath != path
        filesMode = FILES_MODE_FOLDER
        filesFolderLoaded = true
        filesCurrentPath = path
        filesCurrentParent = listing.parent
        filesEntries = listing.entries
        filesLoadingView.visibility = View.GONE
        filesRootsScroll.visibility = View.GONE
        filesList.visibility = View.VISIBLE
        filesPath.text = path
        setUpEnabled(listing.parent != null)
        setFilesFolderTools(true)
        if (changed) {
            // A fresh folder starts with an empty search box; sort order sticks.
            filesQuery = ""
            if (filesSearch.text.isNotEmpty()) filesSearch.setText("")
            filesEmpty.text = getString(R.string.files_empty)
            filesList.setSelection(0)
        }
        applyFilesView()
        if (listing.truncated) toast(getString(R.string.files_truncated_toast))
    }

    // ------------------------------------------------------ files: transfers
    private fun showTransferCard(title: String) {
        filesTransferTitle.text = title
        filesTransferBar.isIndeterminate = false
        filesTransferBar.progress = 0
        filesTransferInfo.text = getString(R.string.files_progress_starting)
        filesTransferCard.visibility = View.VISIBLE
        filesUploadBtn.isEnabled = false
        filesUploadBtn.alpha = 0.5f
        fileAdapter?.setTransferBusy(true)
    }

    private fun hideTransferCard() {
        if (!::filesTransferCard.isInitialized) return
        filesTransferCard.visibility = View.GONE
        filesTransferBar.isIndeterminate = false
        filesTransferBar.progress = 0
        filesTransferInfo.text = ""
        filesUploadBtn.isEnabled = true
        filesUploadBtn.alpha = 1f
        fileAdapter?.setTransferBusy(false)
    }

    private fun finishTransfer(transfer: Transfer) {
        if (activeTransfer !== transfer) return
        activeTransfer = null
        transfer.call = null
        hideTransferCard()
    }

    private fun cancelActiveTransfer(showToast: Boolean) {
        val transfer = activeTransfer ?: return
        val call = transfer.call
        finishTransfer(transfer)
        call?.cancel()
        if (showToast) {
            val message = if (transfer.upload) R.string.files_upload_cancelled else R.string.files_download_cancelled
            toast(getString(message))
        }
    }

    private fun onTransferProgress(transfer: Transfer, sent: Long, total: Long) {
        val knownTotal = if (total > 0) total else transfer.total
        if (knownTotal > 0) transfer.total = knownTotal
        runOnUiThread {
            if (isFinishing || isDestroyed) return@runOnUiThread
            if (activeTransfer !== transfer) return@runOnUiThread
            if (knownTotal > 0) {
                val percent = Sync.transferPercent(sent, knownTotal)
                filesTransferBar.isIndeterminate = false
                filesTransferBar.progress = percent.coerceIn(0, 100)
                filesTransferInfo.text = getString(
                    R.string.files_progress_known,
                    percent.coerceIn(0, 100),
                    Fmt.bytes(sent),
                    Fmt.bytes(knownTotal)
                )
            } else {
                filesTransferBar.isIndeterminate = true
                filesTransferInfo.text = getString(R.string.files_progress_unknown, Fmt.bytes(sent))
            }
        }
    }

    private fun openPhoneSource(uri: Uri): InputStream {
        val stream = try {
            contentResolver.openInputStream(uri)
        } catch (e: Exception) {
            throw LocalIoException(e.message ?: "Could not read the selected file")
        }
        return stream ?: throw LocalIoException("Could not read the selected file")
    }

    private fun openPhoneDestination(uri: Uri): OutputStream {
        val stream = try {
            contentResolver.openOutputStream(uri, "wt") ?: contentResolver.openOutputStream(uri, "w")
        } catch (e: Exception) {
            throw IOException(e.message ?: "Could not save the file on the phone", e)
        }
        return stream ?: throw IOException("Could not save the file on the phone")
    }

    @Suppress("DEPRECATION")
    private fun pickUploadFile() {
        if (!loggedIn) return
        if (activeTransfer != null) {
            toast(getString(R.string.files_upload_busy))
            return
        }
        val dir = filesCurrentPath
        if (filesMode != FILES_MODE_FOLDER || dir == null) {
            toast(getString(R.string.files_upload_need_folder))
            return
        }
        pendingUploadDir = dir
        val intent = Intent(Intent.ACTION_OPEN_DOCUMENT).apply {
            addCategory(Intent.CATEGORY_OPENABLE)
            type = "*/*"
        }
        try {
            startActivityForResult(intent, REQ_UPLOAD_FILE)
        } catch (e: ActivityNotFoundException) {
            pendingUploadDir = null
            toast(getString(R.string.files_picker_missing))
        }
    }

    @Suppress("DEPRECATION")
    private fun requestDownload(entry: FileEntry) {
        if (!loggedIn || entry.isDir) return
        if (activeTransfer != null) {
            toast(getString(R.string.files_upload_busy))
            return
        }
        pendingDownload = entry
        val intent = Intent(Intent.ACTION_CREATE_DOCUMENT).apply {
            addCategory(Intent.CATEGORY_OPENABLE)
            type = "application/octet-stream"
            putExtra(Intent.EXTRA_TITLE, entry.name)
        }
        try {
            startActivityForResult(intent, REQ_SAVE_DOWNLOAD)
        } catch (e: ActivityNotFoundException) {
            pendingDownload = null
            toast(getString(R.string.files_picker_missing))
        }
    }

    @Deprecated("Deprecated in Java")
    @Suppress("DEPRECATION")
    override fun onActivityResult(requestCode: Int, resultCode: Int, data: Intent?) {
        super.onActivityResult(requestCode, resultCode, data)
        if (requestCode == REQ_UPLOAD_FILE) {
            val dir = pendingUploadDir
            pendingUploadDir = null
            val uri = data?.data
            if (resultCode != RESULT_OK || uri == null || dir == null || !loggedIn) return
            handlePickedUpload(dir, uri)
        } else if (requestCode == REQ_SAVE_DOWNLOAD) {
            val entry = pendingDownload
            pendingDownload = null
            val uri = data?.data
            if (resultCode != RESULT_OK || uri == null || entry == null || !loggedIn) return
            startDownload(entry, uri)
        }
    }

    private fun handlePickedUpload(dir: String, uri: Uri) {
        var name = ""
        var size = -1L
        try {
            contentResolver.query(
                uri,
                arrayOf(OpenableColumns.DISPLAY_NAME, OpenableColumns.SIZE),
                null,
                null,
                null
            )?.use { cursor ->
                if (cursor.moveToFirst()) {
                    val nameIndex = cursor.getColumnIndex(OpenableColumns.DISPLAY_NAME)
                    if (nameIndex >= 0 && !cursor.isNull(nameIndex)) {
                        name = cursor.getString(nameIndex).orEmpty()
                    }
                    val sizeIndex = cursor.getColumnIndex(OpenableColumns.SIZE)
                    if (sizeIndex >= 0 && !cursor.isNull(sizeIndex)) {
                        size = cursor.getLong(sizeIndex)
                    }
                }
            }
        } catch (e: Exception) {
            toast(getString(R.string.files_pick_failed))
            return
        }
        name = name.trim()
        if (name.isEmpty()) {
            name = uri.lastPathSegment
                ?.substringAfterLast('/')
                ?.substringAfterLast(':')
                ?.trim()
                .orEmpty()
            if (name.isEmpty()) name = "upload.bin"
        }
        if (size < 0L) size = -1L
        // The agent re-checks everything; this check only lets us ask about
        // overwriting up front instead of failing with a conflict error.
        val conflict = if (dir == filesCurrentPath) Sync.findConflict(filesEntries, name) else null
        if (conflict != null) {
            if (conflict.isDir) {
                toast(getString(R.string.files_conflict_folder))
                return
            }
            showConfirm(
                title = getString(R.string.files_overwrite_title, name),
                message = getString(R.string.files_overwrite_msg),
                positive = getString(R.string.files_overwrite_confirm),
                danger = true
            ) {
                beginUpload(dir, uri, name, size, overwrite = true)
            }
        } else {
            beginUpload(dir, uri, name, size, overwrite = false)
        }
    }

    private fun beginUpload(dir: String, uri: Uri, name: String, size: Long, overwrite: Boolean) {
        if (!loggedIn) return
        if (activeTransfer != null) {
            toast(getString(R.string.files_upload_busy))
            return
        }
        val client = api ?: return
        val transfer = Transfer(++transferSeq, upload = true, name = name, uri = uri)
        transfer.total = if (size > 0L) size else -1L
        activeTransfer = transfer
        showTransferCard(getString(R.string.files_uploading, name))
        val call = client.uploadFile(
            dir = dir,
            name = name,
            overwrite = overwrite,
            size = size,
            openSource = { openPhoneSource(uri) },
            onProgress = { sent, total -> onTransferProgress(transfer, sent, total) },
            cb = object : ApiCallback<UploadResult> {
                override fun onSuccess(value: UploadResult) {
                    runOnUiThread {
                        if (isFinishing || isDestroyed) return@runOnUiThread
                        if (api !== client || !loggedIn) return@runOnUiThread
                        if (activeTransfer !== transfer) return@runOnUiThread
                        finishTransfer(transfer)
                        val label = value.name.ifBlank { name }
                        when {
                            value.dryRun -> toast(getString(R.string.files_dry_run))
                            value.overwritten -> toast(getString(R.string.files_uploaded_overwritten, label))
                            else -> toast(getString(R.string.files_uploaded, label))
                        }
                        if (!value.dryRun && dir == filesCurrentPath) reloadCurrentFolder()
                    }
                }

                override fun onError(error: ApiException) {
                    runOnUiThread {
                        if (isFinishing || isDestroyed) return@runOnUiThread
                        if (api !== client || !loggedIn) return@runOnUiThread
                        if (activeTransfer !== transfer) return@runOnUiThread
                        finishTransfer(transfer)
                        if (error.isUnauthorized) {
                            handleUnauthorized(getString(R.string.session_expired))
                            return@runOnUiThread
                        }
                        toast(getString(R.string.files_upload_failed, filesErrorText(error, upload = true)))
                    }
                }
            }
        )
        transfer.call = call
    }

    private fun startDownload(entry: FileEntry, uri: Uri) {
        if (!loggedIn) return
        if (activeTransfer != null) {
            toast(getString(R.string.files_upload_busy))
            return
        }
        val client = api ?: return
        val transfer = Transfer(++transferSeq, upload = false, name = entry.name, uri = uri)
        transfer.total = if (entry.size > 0L) entry.size else -1L
        activeTransfer = transfer
        showTransferCard(getString(R.string.files_downloading, entry.name))
        val call = client.downloadFile(
            path = entry.path,
            openSink = { openPhoneDestination(uri) },
            onProgress = { sent, total -> onTransferProgress(transfer, sent, total) },
            cb = object : ApiCallback<DownloadResult> {
                override fun onSuccess(value: DownloadResult) {
                    runOnUiThread {
                        if (isFinishing || isDestroyed) return@runOnUiThread
                        if (api !== client || !loggedIn) return@runOnUiThread
                        if (activeTransfer !== transfer) return@runOnUiThread
                        finishTransfer(transfer)
                        toast(getString(R.string.files_downloaded, entry.name, Fmt.bytes(value.bytes)))
                    }
                }

                override fun onError(error: ApiException) {
                    runOnUiThread {
                        if (isFinishing || isDestroyed) return@runOnUiThread
                        if (api !== client || !loggedIn) return@runOnUiThread
                        if (activeTransfer !== transfer) return@runOnUiThread
                        finishTransfer(transfer)
                        if (error.isUnauthorized) {
                            handleUnauthorized(getString(R.string.session_expired))
                            return@runOnUiThread
                        }
                        toast(getString(R.string.files_download_failed, filesErrorText(error, upload = false)))
                    }
                }
            }
        )
        transfer.call = call
    }

    // --------------------------------------------------------- files: delete
    private fun confirmDelete(entry: FileEntry) {
        if (!loggedIn || filesDeleting) return
        if (filesMutating) {
            toast(getString(R.string.files_op_busy))
            return
        }
        if (activeTransfer != null) {
            toast(getString(R.string.files_upload_busy))
            return
        }
        showConfirm(
            title = getString(R.string.files_delete_title, entry.name),
            message = getString(if (entry.isDir) R.string.files_delete_dir_msg else R.string.files_delete_file_msg),
            positive = getString(R.string.files_delete_confirm),
            danger = true
        ) { deleteEntry(entry) }
    }

    private fun deleteEntry(entry: FileEntry) {
        if (!loggedIn || filesDeleting) return
        val client = api ?: return
        filesDeleting = true
        val dir = filesCurrentPath
        client.deleteFile(entry.path, object : ApiCallback<DeleteResult> {
            override fun onSuccess(value: DeleteResult) {
                runOnUiThread {
                    if (isFinishing || isDestroyed) return@runOnUiThread
                    if (api !== client || !loggedIn) return@runOnUiThread
                    filesDeleting = false
                    if (value.dryRun) {
                        toast(getString(R.string.files_dry_run))
                    } else {
                        toast(getString(R.string.files_deleted, entry.name))
                        if (dir != null && dir == filesCurrentPath) reloadCurrentFolder()
                    }
                }
            }

            override fun onError(error: ApiException) {
                runOnUiThread {
                    if (isFinishing || isDestroyed) return@runOnUiThread
                    if (api !== client || !loggedIn) return@runOnUiThread
                    filesDeleting = false
                    if (error.isUnauthorized) {
                        handleUnauthorized(getString(R.string.session_expired))
                        return@runOnUiThread
                    }
                    if (error.code == 404 && dir != null && dir == filesCurrentPath) reloadCurrentFolder()
                    toast(getString(R.string.files_delete_failed, filesErrorText(error, upload = false)))
                }
            }
        })
    }

    // ------------------------------------------------- files: rename + mkdir
    private fun showRenameDialog(entry: FileEntry) {
        if (!loggedIn) return
        if (filesMutating || filesDeleting) {
            toast(getString(R.string.files_op_busy))
            return
        }
        if (activeTransfer != null) {
            toast(getString(R.string.files_upload_busy))
            return
        }
        nameDialogMode = NAME_DIALOG_RENAME
        nameDialogEntry = entry
        nameTitle.text = getString(R.string.files_rename_title, entry.name)
        nameDesc.text = getString(R.string.files_rename_msg)
        nameInput.hint = getString(R.string.files_rename_hint)
        nameConfirm.text = getString(R.string.files_rename_confirm)
        nameInput.setText(entry.name)
        showNameDialog()
    }

    private fun showNewFolderDialog() {
        if (!loggedIn) return
        val dir = filesCurrentPath
        if (filesMode != FILES_MODE_FOLDER || dir == null) {
            toast(getString(R.string.files_need_folder))
            return
        }
        if (filesMutating || filesDeleting) {
            toast(getString(R.string.files_op_busy))
            return
        }
        if (activeTransfer != null) {
            toast(getString(R.string.files_upload_busy))
            return
        }
        nameDialogMode = NAME_DIALOG_MKDIR
        nameDialogEntry = null
        nameTitle.text = getString(R.string.files_new_folder_title)
        nameDesc.text = getString(R.string.files_new_folder_desc)
        nameInput.hint = getString(R.string.files_new_folder_hint)
        nameConfirm.text = getString(R.string.files_create_confirm)
        nameInput.setText("")
        showNameDialog()
    }

    private fun showNameDialog() {
        nameOverlay.visibility = View.VISIBLE
        nameInput.post {
            if (nameOverlay.visibility != View.VISIBLE) return@post
            nameInput.requestFocus()
            nameInput.setSelection(nameInput.text.length)
            val imm = getSystemService(INPUT_METHOD_SERVICE) as? InputMethodManager
            imm?.showSoftInput(nameInput, InputMethodManager.SHOW_IMPLICIT)
        }
    }

    private fun hideNameDialog() {
        if (!::nameOverlay.isInitialized) return
        hideKeyboard(nameInput)
        nameOverlay.visibility = View.GONE
        nameDialogMode = NAME_DIALOG_NONE
        nameDialogEntry = null
    }

    private fun submitNameDialog() {
        val mode = nameDialogMode
        if (mode == NAME_DIALOG_NONE) return
        val name = nameInput.text.toString().trim()
        if (name.isEmpty()) {
            toast(getString(R.string.files_name_empty))
            return
        }
        val entry = nameDialogEntry
        val dir = filesCurrentPath
        hideNameDialog()
        if (!loggedIn) return
        if (filesMutating || filesDeleting) {
            toast(getString(R.string.files_op_busy))
            return
        }
        if (activeTransfer != null) {
            toast(getString(R.string.files_upload_busy))
            return
        }
        when (mode) {
            NAME_DIALOG_RENAME -> {
                if (entry == null || name == entry.name) return
                val conflict = Sync.findConflict(filesEntries, name)
                if (conflict != null && conflict.path != entry.path) {
                    toast(getString(R.string.files_err_conflict))
                    return
                }
                requestRename(entry, name)
            }
            NAME_DIALOG_MKDIR -> {
                if (dir == null || filesMode != FILES_MODE_FOLDER) {
                    toast(getString(R.string.files_need_folder))
                    return
                }
                if (Sync.findConflict(filesEntries, name) != null) {
                    toast(getString(R.string.files_err_conflict))
                    return
                }
                requestCreateFolder(dir, name)
            }
        }
    }

    private fun requestRename(entry: FileEntry, name: String) {
        val client = api ?: return
        filesMutating = true
        val seq = ++filesOpSeq
        client.renameFile(entry.path, name, object : ApiCallback<FileOpResult> {
            override fun onSuccess(value: FileOpResult) {
                runOnUiThread {
                    if (isFinishing || isDestroyed) return@runOnUiThread
                    if (api !== client || !loggedIn || seq != filesOpSeq) return@runOnUiThread
                    filesMutating = false
                    if (value.dryRun) {
                        toast(getString(R.string.files_dry_run))
                    } else {
                        toast(getString(R.string.files_renamed, value.name.ifBlank { name }))
                        if (filesCurrentPath != null) reloadCurrentFolder()
                    }
                }
            }

            override fun onError(error: ApiException) {
                runOnUiThread {
                    if (isFinishing || isDestroyed) return@runOnUiThread
                    if (api !== client || !loggedIn || seq != filesOpSeq) return@runOnUiThread
                    filesMutating = false
                    if (error.isUnauthorized) {
                        handleUnauthorized(getString(R.string.session_expired))
                        return@runOnUiThread
                    }
                    if (error.code == 404) reloadCurrentFolder()
                    toast(getString(R.string.files_rename_failed, filesErrorText(error, upload = false)))
                }
            }
        })
    }

    private fun requestCreateFolder(dir: String, name: String) {
        val client = api ?: return
        filesMutating = true
        val seq = ++filesOpSeq
        client.createFolder(dir, name, object : ApiCallback<FileOpResult> {
            override fun onSuccess(value: FileOpResult) {
                runOnUiThread {
                    if (isFinishing || isDestroyed) return@runOnUiThread
                    if (api !== client || !loggedIn || seq != filesOpSeq) return@runOnUiThread
                    filesMutating = false
                    if (value.dryRun) {
                        toast(getString(R.string.files_dry_run))
                    } else {
                        toast(getString(R.string.files_folder_created, value.name.ifBlank { name }))
                        if (dir == filesCurrentPath) reloadCurrentFolder()
                    }
                }
            }

            override fun onError(error: ApiException) {
                runOnUiThread {
                    if (isFinishing || isDestroyed) return@runOnUiThread
                    if (api !== client || !loggedIn || seq != filesOpSeq) return@runOnUiThread
                    filesMutating = false
                    if (error.isUnauthorized) {
                        handleUnauthorized(getString(R.string.session_expired))
                        return@runOnUiThread
                    }
                    if (error.code == 404 && dir == filesCurrentPath) reloadCurrentFolder()
                    toast(getString(R.string.files_create_failed, filesErrorText(error, upload = false)))
                }
            }
        })
    }

    // --------------------------------------------------- files: image preview
    private fun previewImage(entry: FileEntry) {
        if (!loggedIn) return
        if (previewLoading) {
            toast(getString(R.string.files_preview_loading))
            return
        }
        if (entry.size > Sync.MAX_PREVIEW_BYTES) {
            toast(getString(R.string.files_preview_too_large))
            return
        }
        val client = api ?: return
        closePreview()
        previewLoading = true
        val temp = File(cacheDir, "preview_image.tmp")
        previewTemp = temp
        toast(getString(R.string.files_preview_loading))
        val call = client.downloadPreview(
            path = entry.path,
            dest = temp,
            maxBytes = Sync.MAX_PREVIEW_BYTES,
            cb = object : ApiCallback<Long> {
                override fun onSuccess(value: Long) {
                    val bitmap = decodePreview(temp)
                    runOnUiThread {
                        if (isFinishing || isDestroyed) {
                            bitmap?.recycle()
                            temp.delete()
                            return@runOnUiThread
                        }
                        if (api !== client || !loggedIn || previewTemp !== temp) {
                            bitmap?.recycle()
                            temp.delete()
                            return@runOnUiThread
                        }
                        previewCall = null
                        previewLoading = false
                        if (bitmap == null) {
                            temp.delete()
                            previewTemp = null
                            toast(getString(R.string.files_preview_failed, getString(R.string.files_preview_bad_image)))
                            return@runOnUiThread
                        }
                        previewBitmap = bitmap
                        imageTitle.text = entry.name
                        imagePreview.setImageBitmap(bitmap)
                        imageOverlay.visibility = View.VISIBLE
                    }
                }

                override fun onError(error: ApiException) {
                    temp.delete()
                    runOnUiThread {
                        if (isFinishing || isDestroyed) return@runOnUiThread
                        if (api !== client || !loggedIn || previewTemp !== temp) return@runOnUiThread
                        previewCall = null
                        previewLoading = false
                        previewTemp = null
                        if (error.isUnauthorized) {
                            handleUnauthorized(getString(R.string.session_expired))
                            return@runOnUiThread
                        }
                        if (error.code == ApiClient.PREVIEW_TOO_LARGE_ERROR) {
                            toast(getString(R.string.files_preview_too_large))
                        } else {
                            toast(getString(R.string.files_preview_failed, filesErrorText(error, upload = false)))
                        }
                    }
                }
            }
        )
        previewCall = call
    }

    /** Decodes downsampled (max side 2048 px) so huge photos never exhaust memory. */
    private fun decodePreview(file: File): Bitmap? {
        return try {
            val bounds = BitmapFactory.Options().apply { inJustDecodeBounds = true }
            BitmapFactory.decodeFile(file.absolutePath, bounds)
            if (bounds.outWidth <= 0 || bounds.outHeight <= 0) return null
            var sample = 1
            val longest = maxOf(bounds.outWidth, bounds.outHeight)
            while (longest / sample > 2048) sample *= 2
            val options = BitmapFactory.Options().apply { inSampleSize = sample }
            BitmapFactory.decodeFile(file.absolutePath, options)
        } catch (e: OutOfMemoryError) {
            null
        } catch (e: Exception) {
            null
        }
    }

    private fun closePreview() {
        if (!::imageOverlay.isInitialized) return
        imageOverlay.visibility = View.GONE
        imagePreview.setImageDrawable(null)
        previewBitmap?.let { if (!it.isRecycled) it.recycle() }
        previewBitmap = null
        previewCall?.cancel()
        previewCall = null
        previewLoading = false
        previewTemp?.delete()
        previewTemp = null
    }

    private fun filesErrorText(error: ApiException, upload: Boolean): String {
        val detail = error.message?.trim().orEmpty()
        return when (error.code) {
            0 -> getString(R.string.files_err_unreachable)
            ApiClient.LOCAL_IO_ERROR -> if (upload) {
                getString(R.string.files_pick_failed)
            } else {
                getString(R.string.files_err_local_save, detail.ifBlank { "I/O error" })
            }
            400 -> if (detail.contains("drive root", ignoreCase = true)) {
                getString(R.string.files_err_drive_root)
            } else {
                getString(R.string.files_err_invalid, detail.ifBlank { "HTTP 400" })
            }
            403 -> getString(R.string.files_err_access)
            404 -> getString(R.string.files_err_not_found)
            409 -> if (detail.contains("folder", ignoreCase = true)) {
                getString(R.string.files_conflict_folder)
            } else {
                getString(R.string.files_err_conflict)
            }
            413 -> getString(R.string.files_err_too_large)
            422 -> getString(R.string.files_err_invalid, detail.ifBlank { "HTTP 422" })
            else -> getString(R.string.files_err_failed, detail.ifBlank { "HTTP ${error.code}" })
        }
    }

    // ====================================================== TOOLS: CLIPBOARD ===
    private fun resetClipboard() {
        clipboardLoadSeq++
        clipboardActionSeq++
        clipboardLoading = false
        clipboardBusyAction = 0
        clipboardPc = null
        clipboardPcError = null
        clipboardPhoneText = null
        lastClipboardLoadAt = 0L
        clipboardPcPreview.text = getString(R.string.clipboard_pc_empty)
        clipboardPcPreview.setTextColor(themeColor(R.attr.text_muted))
        clipboardPcMeta.text = ""
        clipboardPcMeta.setTextColor(themeColor(R.attr.text_muted))
        clipboardPhonePreview.text = getString(R.string.clipboard_phone_empty)
        clipboardPhonePreview.setTextColor(themeColor(R.attr.text_muted))
        clipboardPhoneMeta.text = ""
        clipboardPhoneMeta.setTextColor(themeColor(R.attr.text_muted))
        setPcClipboardActionsEnabled(false)
        clipboardPhoneSend.isEnabled = false
        clipboardPhoneSend.alpha = 0.45f
    }

    /** Drops in-flight clipboard requests without touching the views. */
    private fun cancelPendingClipboardWork() {
        clipboardLoadSeq++
        clipboardLoading = false
        clipboardActionSeq++
        clipboardBusyAction = 0
    }

    private fun setPcClipboardActionsEnabled(enabled: Boolean) {
        clipboardPcCopy.isEnabled = enabled
        clipboardPcCopy.alpha = if (enabled) 1f else 0.45f
        clipboardPcPaste.isEnabled = enabled
        clipboardPcPaste.alpha = if (enabled) 1f else 0.45f
    }

    private fun loadPcClipboard(silent: Boolean) {
        if (clipboardLoading || !loggedIn) return
        val client = api ?: return
        clipboardLoading = true
        lastClipboardLoadAt = SystemClock.elapsedRealtime()
        val seq = ++clipboardLoadSeq
        if (!silent) {
            clipboardPcPreview.text = getString(R.string.clipboard_loading)
            clipboardPcPreview.setTextColor(themeColor(R.attr.text_muted))
            clipboardPcMeta.text = ""
        }
        client.getClipboard(object : ApiCallback<ClipboardState> {
            override fun onSuccess(value: ClipboardState) {
                runOnUiThread {
                    if (isFinishing || isDestroyed) return@runOnUiThread
                    if (api !== client || !loggedIn || seq != clipboardLoadSeq) return@runOnUiThread
                    clipboardLoading = false
                    clipboardPc = value
                    clipboardPcError = null
                    renderPcClipboard()
                }
            }

            override fun onError(error: ApiException) {
                runOnUiThread {
                    if (isFinishing || isDestroyed) return@runOnUiThread
                    if (api !== client || !loggedIn || seq != clipboardLoadSeq) return@runOnUiThread
                    clipboardLoading = false
                    if (error.isUnauthorized) {
                        handleUnauthorized(getString(R.string.session_expired))
                        return@runOnUiThread
                    }
                    // A failed background poll keeps the last good clipboard on screen.
                    if (silent && clipboardPc != null) return@runOnUiThread
                    clipboardPc = null
                    clipboardPcError = clipboardFailure(R.string.clipboard_copy_failed, error)
                    renderPcClipboard()
                }
            }
        })
    }

    private fun renderPcClipboard() {
        val error = clipboardPcError
        if (error != null) {
            clipboardPcPreview.text = error
            clipboardPcPreview.setTextColor(themeColor(R.attr.danger))
            clipboardPcMeta.text = ""
            setPcClipboardActionsEnabled(false)
            return
        }
        val state = clipboardPc
        if (state == null || state.text.isEmpty()) {
            clipboardPcPreview.text = getString(R.string.clipboard_pc_empty)
            clipboardPcPreview.setTextColor(themeColor(R.attr.text_muted))
            clipboardPcMeta.text = ""
            setPcClipboardActionsEnabled(false)
            return
        }
        clipboardPcPreview.text = Sync.preview(state.text)
        clipboardPcPreview.setTextColor(themeColor(R.attr.text_primary))
        val total = if (state.totalLength > 0) state.totalLength else Sync.charCount(state.text)
        val meta = StringBuilder(getString(R.string.clipboard_meta, total))
        if (state.truncated) {
            meta.append("\n").append(getString(R.string.clipboard_pc_truncated_hint))
        }
        clipboardPcMeta.text = meta.toString()
        clipboardPcMeta.setTextColor(themeColor(if (state.truncated) R.attr.warning else R.attr.text_muted))
        setPcClipboardActionsEnabled(true)
    }

    private fun readPhoneClipboardText(): String? {
        // Android 10+ blocks clipboard reads for apps that are not in front.
        if (!appVisible) return null
        return try {
            val manager = getSystemService(CLIPBOARD_SERVICE) as? ClipboardManager ?: return null
            val clip = manager.primaryClip ?: return null
            if (clip.itemCount <= 0) return null
            clip.getItemAt(0).coerceToText(this)?.toString()?.takeIf { it.isNotEmpty() }
        } catch (e: Exception) {
            null
        }
    }

    private fun refreshPhoneClipboard() {
        clipboardPhoneText = readPhoneClipboardText()
        renderPhoneClipboard()
    }

    private fun renderPhoneClipboard() {
        val text = clipboardPhoneText
        if (text.isNullOrEmpty()) {
            clipboardPhonePreview.text = getString(R.string.clipboard_phone_empty)
            clipboardPhonePreview.setTextColor(themeColor(R.attr.text_muted))
            clipboardPhoneMeta.text = ""
            clipboardPhoneMeta.setTextColor(themeColor(R.attr.text_muted))
            clipboardPhoneSend.isEnabled = false
            clipboardPhoneSend.alpha = 0.45f
            return
        }
        clipboardPhonePreview.text = Sync.preview(text)
        clipboardPhonePreview.setTextColor(themeColor(R.attr.text_primary))
        val chars = Sync.charCount(text)
        val bytes = Sync.utf8Length(text)
        val tooLarge = bytes > Sync.MAX_CLIPBOARD_BYTES
        if (tooLarge) {
            clipboardPhoneMeta.text =
                getString(R.string.clipboard_phone_too_large_meta, chars, Fmt.bytes(bytes.toLong()))
            clipboardPhoneMeta.setTextColor(themeColor(R.attr.danger))
        } else {
            clipboardPhoneMeta.text = getString(R.string.clipboard_phone_meta, chars, Fmt.bytes(bytes.toLong()))
            clipboardPhoneMeta.setTextColor(themeColor(R.attr.text_muted))
        }
        clipboardPhoneSend.isEnabled = !tooLarge
        clipboardPhoneSend.alpha = if (tooLarge) 0.45f else 1f
    }

    private fun copyPcClipboardToPhone() {
        val state = clipboardPc
        if (state == null || state.text.isEmpty()) {
            toast(getString(R.string.clipboard_pc_empty))
            return
        }
        try {
            val manager = getSystemService(CLIPBOARD_SERVICE) as? ClipboardManager
                ?: throw IllegalStateException("Clipboard unavailable")
            manager.setPrimaryClip(ClipData.newPlainText(getString(R.string.app_name), state.text))
            toast(getString(R.string.clipboard_copied_to_phone))
            refreshPhoneClipboard()
        } catch (e: Exception) {
            toast(getString(R.string.clipboard_copy_failed, e.message ?: "Clipboard unavailable"))
        }
    }

    private fun sendPhoneClipboardToPc() {
        if (clipboardBusyAction != 0 || !loggedIn) return
        // Read again on tap: the user may have copied something new.
        refreshPhoneClipboard()
        val text = clipboardPhoneText
        if (text.isNullOrEmpty()) {
            toast(getString(R.string.clipboard_empty_phone))
            return
        }
        if (Sync.utf8Length(text) > Sync.MAX_CLIPBOARD_BYTES) {
            toast(getString(R.string.clipboard_too_large))
            return
        }
        val client = api ?: return
        val seq = ++clipboardActionSeq
        clipboardBusyAction = CLIP_ACTION_SEND
        client.setClipboard(text, object : ApiCallback<ClipboardWriteResult> {
            override fun onSuccess(value: ClipboardWriteResult) {
                runOnUiThread {
                    if (isFinishing || isDestroyed) return@runOnUiThread
                    if (api !== client || !loggedIn || seq != clipboardActionSeq) return@runOnUiThread
                    clipboardBusyAction = 0
                    if (value.dryRun) {
                        toast(getString(R.string.clipboard_dry_run))
                    } else {
                        toast(getString(R.string.clipboard_sent_to_pc))
                        loadPcClipboard(silent = true)
                    }
                }
            }

            override fun onError(error: ApiException) {
                runOnUiThread {
                    if (isFinishing || isDestroyed) return@runOnUiThread
                    if (api !== client || !loggedIn || seq != clipboardActionSeq) return@runOnUiThread
                    clipboardBusyAction = 0
                    if (error.isUnauthorized) {
                        handleUnauthorized(getString(R.string.session_expired))
                        return@runOnUiThread
                    }
                    toast(clipboardFailure(R.string.clipboard_send_failed, error))
                }
            }
        })
    }

    /** Sends Ctrl+V on the PC, pasting whatever is already on the PC clipboard. */
    private fun pastePcClipboardOnPc() {
        if (clipboardBusyAction != 0 || !loggedIn) return
        val state = clipboardPc
        if (state == null || state.text.isEmpty()) {
            toast(getString(R.string.clipboard_empty_pc))
            return
        }
        val client = api ?: return
        val seq = ++clipboardActionSeq
        clipboardBusyAction = CLIP_ACTION_PASTE_PC
        client.remotePaste(object : ApiCallback<RemotePasteResult> {
            override fun onSuccess(value: RemotePasteResult) {
                runOnUiThread {
                    if (isFinishing || isDestroyed) return@runOnUiThread
                    if (api !== client || !loggedIn || seq != clipboardActionSeq) return@runOnUiThread
                    clipboardBusyAction = 0
                    val message = if (value.dryRun) R.string.clipboard_dry_run else R.string.clipboard_pasted_on_pc
                    toast(getString(message))
                }
            }

            override fun onError(error: ApiException) {
                runOnUiThread {
                    if (isFinishing || isDestroyed) return@runOnUiThread
                    if (api !== client || !loggedIn || seq != clipboardActionSeq) return@runOnUiThread
                    clipboardBusyAction = 0
                    if (error.isUnauthorized) {
                        handleUnauthorized(getString(R.string.session_expired))
                        return@runOnUiThread
                    }
                    toast(clipboardFailure(R.string.clipboard_paste_failed, error))
                }
            }
        })
    }

    /**
     * Quick Paste: takes the phone clipboard and types it into the focused
     * window on the PC in one tap (agent copies it, sends Ctrl+V, restores
     * the PC clipboard).
     */
    private fun quickPastePhoneToPc() {
        if (clipboardBusyAction != 0 || !loggedIn) return
        val text = readPhoneClipboardText()
        clipboardPhoneText = text
        if (text.isNullOrEmpty()) {
            toast(getString(R.string.clipboard_empty_phone))
            return
        }
        // The agent's remote text action is limited to 2000 characters.
        val limited = Sync.limitChars(text, Sync.MAX_QUICK_PASTE_CHARS)
        val truncated = limited.length != text.length
        val client = api ?: return
        val seq = ++clipboardActionSeq
        clipboardBusyAction = CLIP_ACTION_QUICK_PASTE
        client.pasteText(limited, object : ApiCallback<RemotePasteResult> {
            override fun onSuccess(value: RemotePasteResult) {
                runOnUiThread {
                    if (isFinishing || isDestroyed) return@runOnUiThread
                    if (api !== client || !loggedIn || seq != clipboardActionSeq) return@runOnUiThread
                    clipboardBusyAction = 0
                    when {
                        value.dryRun -> toast(getString(R.string.clipboard_dry_run))
                        truncated -> toast(getString(R.string.clipboard_quick_paste_truncated))
                        else -> toast(getString(R.string.clipboard_pasted_on_pc))
                    }
                }
            }

            override fun onError(error: ApiException) {
                runOnUiThread {
                    if (isFinishing || isDestroyed) return@runOnUiThread
                    if (api !== client || !loggedIn || seq != clipboardActionSeq) return@runOnUiThread
                    clipboardBusyAction = 0
                    if (error.isUnauthorized) {
                        handleUnauthorized(getString(R.string.session_expired))
                        return@runOnUiThread
                    }
                    toast(clipboardFailure(R.string.clipboard_paste_failed, error))
                }
            }
        })
    }

    private fun clipboardFailure(prefixRes: Int, error: ApiException): String = when (error.code) {
        0 -> getString(R.string.files_err_unreachable)
        413 -> getString(R.string.clipboard_too_large)
        503 -> getString(R.string.clipboard_busy)
        else -> {
            val detail = error.message?.trim().orEmpty().ifBlank { "HTTP ${error.code}" }
            getString(prefixRes, detail)
        }
    }

    /** Fills the screen-keyboard dialog from the phone clipboard. */
    private fun pastePhoneClipboardIntoKeyboard() {
        val text = readPhoneClipboardText()
        if (text.isNullOrEmpty()) {
            toast(getString(R.string.clipboard_empty_phone))
            return
        }
        val limited = Sync.limitChars(text, Sync.MAX_QUICK_PASTE_CHARS)
        keyboardInput.setText(limited)
        keyboardInput.setSelection(limited.length)
        if (limited.length != text.length) toast(getString(R.string.kb_paste_truncated))
    }

    // ================================================================= UTILS ===
    private fun toast(message: String) {
        if (!::toastPill.isInitialized) return
        handler.removeCallbacks(hideToastRunnable)
        toastPill.animate().cancel()
        toastPill.text = message
        toastPill.alpha = 0f
        toastPill.visibility = View.VISIBLE
        toastPill.animate().alpha(1f).setDuration(140L).start()
        handler.postDelayed(hideToastRunnable, 2600L)
    }

    private fun hideKeyboard(view: View) {
        val imm = getSystemService(INPUT_METHOD_SERVICE) as? InputMethodManager ?: return
        imm.hideSoftInputFromWindow(view.windowToken, 0)
    }

    private fun dp(value: Int): Int = (value * resources.displayMetrics.density).roundToInt()

    /** Resolves a theme color attribute (R.attr.*) against the active theme. */
    private fun themeColor(attrRes: Int): Int = Themes.color(this, attrRes)

    companion object {
        private const val PREFS_NAME = "pc_remote_prefs"
        private const val KEY_URL = "base_url"
        private const val KEY_TOKEN = "token"
        private const val KEY_HOSTNAME = "hostname"
        private const val KEY_TERM_SHELL = "terminal_shell"
        private const val KEY_LANG = "language_mode"
        private const val KEY_REMEMBER = "remember_pc"

        private const val TAB_DASHBOARD = 0
        private const val TAB_PROCESSES = 1
        private const val TAB_DISKS = 2
        private const val TAB_REMOTE = 3
        private const val TAB_TERMINAL = 4
        private const val TAB_TOOLS = 5

        private const val TOOLS_FILES = 0
        private const val TOOLS_CLIPBOARD = 1

        private const val FILES_MODE_ROOTS = 0
        private const val FILES_MODE_FOLDER = 1
        private const val NAME_DIALOG_NONE = 0
        private const val NAME_DIALOG_RENAME = 1
        private const val NAME_DIALOG_MKDIR = 2
        private const val REQ_UPLOAD_FILE = 4101
        private const val REQ_SAVE_DOWNLOAD = 4102
        private const val REQUEST_QR_CAMERA = 4103
        private const val QR_DECODE_INTERVAL_MS = 120L
        private const val QR_INVALID_COOLDOWN_MS = 1500L

        private const val CLIP_ACTION_SEND = 1
        private const val CLIP_ACTION_PASTE_PC = 2
        private const val CLIP_ACTION_QUICK_PASTE = 3
        private const val CLIPBOARD_POLL_MS = 3000L

        private const val SHELL_POWERSHELL = "powershell"
        private const val SHELL_CMD = "cmd"

        private const val TERM_PHASE_IDLE = 0
        private const val TERM_PHASE_SENDING = 1
        private const val TERM_PHASE_RUNNING = 2
        private const val TERM_PHASE_STOPPING = 3

        private const val TERM_POLL_MS = 250L
        private const val TERM_FIRST_POLL_MS = 60L
        private const val TERM_FAST_POLL_MS = 80L
        private const val TERM_POLL_RETRY_MS = 700L
        private const val TERM_MAX_POLL_FAILURES = 6
        private const val TERM_MAX_COMMAND_CHARS = 8000
        private const val TERM_TRANSCRIPT_MAX = 120_000
        private const val TERM_TRANSCRIPT_KEEP = 90_000

        private const val ACTION_SHUTDOWN = "shutdown"
        private const val ACTION_RESTART = "restart"
        private const val ACTION_LOCK = "lock"
        private const val ACTION_CANCEL = "cancel"

        private const val POLL_INTERVAL_MS = 2000L
        private const val DISKS_INTERVAL_MS = 6000L
        private const val REMOTE_RETRY_MS = 3000L
    }
}
