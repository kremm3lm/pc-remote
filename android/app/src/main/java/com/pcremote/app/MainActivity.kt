package com.pcremote.app

import android.app.Activity
import android.content.ActivityNotFoundException
import android.content.Context
import android.content.Intent
import android.content.SharedPreferences
import android.content.res.ColorStateList
import android.graphics.Color
import android.graphics.Typeface
import android.net.Uri
import android.os.Build
import android.os.Bundle
import android.os.Handler
import android.os.Looper
import android.os.SystemClock
import android.text.Editable
import android.text.SpannableStringBuilder
import android.text.Spanned
import android.text.TextWatcher
import android.text.method.PasswordTransformationMethod
import android.text.style.ForegroundColorSpan
import android.text.style.StyleSpan
import android.view.LayoutInflater
import android.view.View
import android.view.WindowInsets
import android.view.WindowInsetsController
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
import org.json.JSONArray
import org.json.JSONObject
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

    // Terminal
    private var termShell = SHELL_POWERSHELL
    private var termPhase = TERM_PHASE_IDLE
    private var termOffset = 0L
    private var termPolling = false
    private var termPollFailures = 0
    private var termGeneration = 0
    private var termAutoScroll = true
    private val termTranscript = SpannableStringBuilder()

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
    private lateinit var loginRemember: CheckBox
    private lateinit var loginError: TextView
    private lateinit var loginBtn: TextView
    private lateinit var loginProgress: ProgressBar
    private lateinit var loginOnlineCode: EditText
    private lateinit var loginOnlineError: TextView
    private lateinit var loginOpenBot: TextView

    private lateinit var mainRoot: View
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

    private lateinit var confirmOverlay: View
    private lateinit var confirmScrim: View
    private lateinit var confirmTitle: TextView
    private lateinit var confirmMessage: TextView
    private lateinit var confirmCancel: TextView
    private lateinit var confirmOk: TextView

    private lateinit var keyboardOverlay: View
    private lateinit var keyboardScrim: View
    private lateinit var keyboardInput: EditText
    private lateinit var kbClose: TextView
    private lateinit var kbSend: TextView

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
    private lateinit var remoteStatus: TextView
    private lateinit var remoteLiveDot: View
    private lateinit var remoteFrameInfo: TextView
    private lateinit var remoteScreen: RemoteScreenView
    private lateinit var remoteTextInput: EditText
    private lateinit var remoteSendText: TextView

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
        super.onCreate(savedInstanceState)
        setContentView(R.layout.activity_main)
        // Views must be bound before the edge-to-edge helper touches `root`.
        prefs = getSharedPreferences(PREFS_NAME, MODE_PRIVATE)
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
    }

    override fun onStop() {
        appVisible = false
        stopPolling()
        stopRemote()
        handler.removeCallbacks(searchDebounce)
        handler.removeCallbacks(termPollRunnable)
        super.onStop()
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
        if (loggedIn && currentTab != TAB_DASHBOARD) {
            selectTab(TAB_DASHBOARD, refresh = false)
            return
        }
        super.onBackPressed()
    }

    override fun onDestroy() {
        remoteSession?.close()
        remoteSession = null
        handler.removeCallbacksAndMessages(null)
        appUpdater.cancel()
        super.onDestroy()
    }

    // ------------------------------------------------------------------ binding
    private fun bindViews() {
        root = findViewById(R.id.root)
        loginScroll = findViewById(R.id.loginScroll)
        loginLang = findViewById(R.id.loginLang)
        loginUrl = findViewById(R.id.loginUrl)
        loginPin = findViewById(R.id.loginPin)
        loginPinToggle = findViewById(R.id.loginPinToggle)
        loginRemember = findViewById(R.id.loginRemember)
        loginError = findViewById(R.id.loginError)
        loginBtn = findViewById(R.id.loginBtn)
        loginProgress = findViewById(R.id.loginProgress)
        loginOnlineCode = findViewById(R.id.loginOnlineCode)
        loginOnlineError = findViewById(R.id.loginOnlineError)
        loginOpenBot = findViewById(R.id.loginOpenBot)

        mainRoot = findViewById(R.id.mainRoot)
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

        confirmOverlay = findViewById(R.id.confirmOverlay)
        confirmScrim = findViewById(R.id.confirmScrim)
        confirmTitle = findViewById(R.id.confirmTitle)
        confirmMessage = findViewById(R.id.confirmMessage)
        confirmCancel = findViewById(R.id.confirmCancel)
        confirmOk = findViewById(R.id.confirmOk)

        keyboardOverlay = findViewById(R.id.keyboardOverlay)
        keyboardScrim = findViewById(R.id.keyboardScrim)
        keyboardInput = findViewById(R.id.keyboardInput)
        kbClose = findViewById(R.id.kbClose)
        kbSend = findViewById(R.id.kbSend)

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
        remoteStatus = findViewById(R.id.remoteStatus)
        remoteLiveDot = findViewById(R.id.remoteLiveDot)
        remoteFrameInfo = findViewById(R.id.remoteFrameInfo)
        remoteScreen = findViewById(R.id.remoteScreen)
        remoteTextInput = findViewById(R.id.remoteTextInput)
        remoteSendText = findViewById(R.id.remoteSendText)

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
    }

    private fun setupEdgeToEdge() {
        window.statusBarColor = Color.TRANSPARENT
        window.navigationBarColor = Color.TRANSPARENT
        if (Build.VERSION.SDK_INT >= 30) {
            window.setDecorFitsSystemWindows(false)
            window.setNavigationBarContrastEnforced(false)
            window.insetsController?.setSystemBarsAppearance(
                0,
                WindowInsetsController.APPEARANCE_LIGHT_STATUS_BARS or
                    WindowInsetsController.APPEARANCE_LIGHT_NAVIGATION_BARS
            )
        } else {
            @Suppress("DEPRECATION")
            window.decorView.systemUiVisibility =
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
        keyboardInput.setOnEditorActionListener { _, actionId, _ ->
            if (actionId == EditorInfo.IME_ACTION_SEND || actionId == EditorInfo.IME_ACTION_DONE) {
                submitKeyboardDialog()
                true
            } else {
                false
            }
        }

        findViewById<View>(R.id.btnShutdown).setOnClickListener { confirmPower(ACTION_SHUTDOWN) }
        findViewById<View>(R.id.btnRestart).setOnClickListener { confirmPower(ACTION_RESTART) }
        findViewById<View>(R.id.btnLock).setOnClickListener { confirmPower(ACTION_LOCK) }
        findViewById<View>(R.id.btnCancelShutdown).setOnClickListener { confirmPower(ACTION_CANCEL) }

        findViewById<View>(R.id.tabDashboard).setOnClickListener { selectTab(TAB_DASHBOARD, refresh = false) }
        findViewById<View>(R.id.tabProcesses).setOnClickListener { selectTab(TAB_PROCESSES, refresh = false) }
        findViewById<View>(R.id.tabDisks).setOnClickListener { selectTab(TAB_DISKS, refresh = false) }
        findViewById<View>(R.id.tabRemote).setOnClickListener { selectTab(TAB_REMOTE, refresh = false) }
        findViewById<View>(R.id.tabTerminal).setOnClickListener { selectTab(TAB_TERMINAL, refresh = false) }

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
            R.id.keyRight to "right"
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

    /**
     * Opens the shared Telegram bot. When the 8-digit pairing code from the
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
    }

    // ------------------------------------------------------------- overlays
    private fun dismissTopOverlay(): Boolean {
        if (::keyboardOverlay.isInitialized && keyboardOverlay.visibility == View.VISIBLE) {
            hideKeyboardDialog()
            return true
        }
        if (::confirmOverlay.isInitialized && confirmOverlay.visibility == View.VISIBLE) {
            hideConfirm()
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
        hideKeyboardDialog()
        hideConfirm()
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
        } ?: "1.3.0"
        sheetVersion.text = getString(R.string.settings_version_format, version)
        sheetLanguageValue.text = currentLangLabel()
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
            is AppUpdater.State.UpToDate, is AppUpdater.State.Ready -> R.color.emerald_bright
            is AppUpdater.State.Failed -> R.color.danger
            is AppUpdater.State.Checking, is AppUpdater.State.Downloading -> R.color.cyan
            is AppUpdater.State.Idle -> R.color.primary
        }
        sheetUpdateValue.setTextColor(getColor(color))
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
        confirmOk.setTextColor(getColor(if (danger) R.color.white else R.color.on_accent))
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
        if (previous == TAB_REMOTE && tab != TAB_REMOTE) stopRemote()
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
        }
    }

    private fun applyTabVisibility() {
        dashboardView.visibility = if (currentTab == TAB_DASHBOARD) View.VISIBLE else View.GONE
        processesView.visibility = if (currentTab == TAB_PROCESSES) View.VISIBLE else View.GONE
        disksView.visibility = if (currentTab == TAB_DISKS) View.VISIBLE else View.GONE
        remoteView.visibility = if (currentTab == TAB_REMOTE) View.VISIBLE else View.GONE
        terminalView.visibility = if (currentTab == TAB_TERMINAL) View.VISIBLE else View.GONE
    }

    private fun updateBottomNav() {
        val items = arrayOf(
            Triple(R.id.tabDashboardIcon, R.id.tabDashboardLabel, currentTab == TAB_DASHBOARD),
            Triple(R.id.tabProcessesIcon, R.id.tabProcessesLabel, currentTab == TAB_PROCESSES),
            Triple(R.id.tabDisksIcon, R.id.tabDisksLabel, currentTab == TAB_DISKS),
            Triple(R.id.tabRemoteIcon, R.id.tabRemoteLabel, currentTab == TAB_REMOTE),
            Triple(R.id.tabTerminalIcon, R.id.tabTerminalLabel, currentTab == TAB_TERMINAL)
        )
        for ((iconId, labelId, selected) in items) {
            val icon = findViewById<ImageView>(iconId)
            val label = findViewById<TextView>(labelId)
            val color = getColor(if (selected) R.color.primary else R.color.text_secondary)
            icon.imageTintList = ColorStateList.valueOf(color)
            label.setTextColor(color)
            label.typeface = resources.getFont(if (selected) R.font.cairo_bold else R.font.cairo_regular)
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
        statusText.text = label ?: getString(if (online) R.string.status_online else R.string.status_offline)
        statusText.setTextColor(
            getColor(
                when {
                    online -> R.color.primary
                    label != null -> R.color.text_secondary
                    else -> R.color.danger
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
        dashCpuTempChip.visibility = View.GONE
        dashCpuTemp.text = ""
        dashGpuCard.visibility = View.GONE
        dashGpuName.text = "—"
        dashGpu.text = "—"
        dashGpuSub.text = "—"
        dashGpuBar.progress = 0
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
                battery < 15.0 -> R.color.danger
                battery < 35.0 -> R.color.warning
                else -> R.color.emerald_bright
            }
            dashBatteryChip.text = pct
            dashBatteryChip.setTextColor(getColor(batteryColor))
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
        dashCpuBar.progressDrawable = getDrawable(levelProgress(info.cpuPercent, emeraldBase = false))
        dashCpuBar.progress = info.cpuPercent.roundToInt().coerceIn(0, 100)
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
            if (gpuPercent == null) {
                dashGpu.text = "—"
                dashGpuBar.progressDrawable = getDrawable(R.drawable.progress_cyan)
                dashGpuBar.progress = 0
            } else {
                dashGpu.text = Fmt.percent(gpuPercent, 0)
                dashGpuBar.progressDrawable = getDrawable(levelProgress(gpuPercent, emeraldBase = false))
                dashGpuBar.progress = gpuPercent.roundToInt().coerceIn(0, 100)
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
        dashRamBar.progressDrawable = getDrawable(levelProgress(info.memoryPercent, emeraldBase = true))
        dashRamBar.progress = info.memoryPercent.roundToInt().coerceIn(0, 100)
        dashRamSub.text = getString(R.string.dash_ram_usage, Fmt.bytes(info.memoryUsed), Fmt.bytes(info.memoryTotal))
    }

    private fun levelColor(percent: Double, primaryBase: Int): Int = when {
        percent >= 85.0 -> R.color.danger
        percent >= 65.0 -> R.color.warning
        else -> primaryBase
    }

    private fun levelProgress(percent: Double, emeraldBase: Boolean): Int = when {
        percent >= 85.0 -> R.drawable.progress_rose
        percent >= 65.0 -> R.drawable.progress_amber
        emeraldBase -> R.drawable.progress_emerald
        else -> R.drawable.progress_cyan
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
            tempC >= 85.0 -> R.color.danger
            tempC >= 70.0 -> R.color.warning
            sky -> R.color.cyan
            else -> R.color.emerald_bright
        }
        val background = when {
            tempC >= 85.0 -> R.drawable.bg_chip_danger
            tempC >= 70.0 -> R.drawable.bg_chip_warning
            sky -> R.drawable.bg_chip_sky
            else -> R.drawable.bg_chip_emerald
        }
        val formatted = Fmt.temperature(tempC)
        val color = getColor(colorRes)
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
            view.setTextColor(getColor(if (selected) R.color.primary else R.color.text_secondary))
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
                percent >= 85.0 -> R.color.danger
                percent >= 65.0 -> R.color.warning
                else -> R.color.emerald_bright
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
                setTextColor(getColor(color))
            }
            card.findViewById<ProgressBar>(R.id.diskBar).apply {
                progressDrawable = getDrawable(levelProgress(percent, emeraldBase = true))
                progress = percent.roundToInt().coerceIn(0, 100)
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
        setRemoteStatus(getString(R.string.status_offline), R.color.text_secondary)
    }

    private fun setRemoteStatus(text: String, colorRes: Int) {
        remoteStatus.text = text
        remoteStatus.setTextColor(getColor(colorRes))
        remoteLiveDot.setBackgroundResource(
            when (colorRes) {
                R.color.primary -> R.drawable.bg_dot_online
                R.color.warning -> R.drawable.bg_dot_idle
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
        setRemoteStatus(getString(R.string.remote_connecting), R.color.text_secondary)

        val session = RemoteSession(
            baseUrl = client.baseUrl,
            token = client.token,
            client = ApiClient.httpClient,
            listener = object : RemoteSession.Listener {
                override fun onScreenOpen(session: RemoteSession) {
                    if (remoteSession !== session) return
                    setRemoteStatus(getString(R.string.remote_streaming), R.color.primary)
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
                        setRemoteStatus(getString(R.string.remote_connected_dims), R.color.primary)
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
                    setRemoteStatus(getString(R.string.remote_lost), R.color.warning)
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
        if (::remoteStatus.isInitialized) setRemoteStatus(getString(R.string.status_offline), R.color.text_secondary)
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
        setTermStatus(getString(R.string.term_ready_shell, termShellName(termShell)), R.color.text_secondary)
        renderTerminal()
    }

    private fun termAddWelcome() {
        termAppend("PC Remote Terminal\n", R.color.primary, bold = true)
        termAppend(getString(R.string.term_welcome_1), R.color.text_muted)
        termAppend(getString(R.string.term_welcome_2), R.color.text_muted)
        termAppend(getString(R.string.term_welcome_3), R.color.text_muted)
    }

    private fun setTermStatus(text: String, colorRes: Int) {
        termStatus.text = text
        termStatus.setTextColor(getColor(colorRes))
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
                termSend.setTextColor(getColor(R.color.text_secondary))
                termSend.isEnabled = false
                termSend.alpha = 0.7f
            }

            TERM_PHASE_RUNNING -> {
                termSend.text = getString(R.string.stop)
                termSend.setBackgroundResource(R.drawable.bg_button_danger)
                termSend.setTextColor(getColor(R.color.white))
                termSend.isEnabled = true
                termSend.alpha = 1f
            }

            TERM_PHASE_STOPPING -> {
                termSend.text = getString(R.string.stopping)
                termSend.setBackgroundResource(R.drawable.bg_button_danger)
                termSend.setTextColor(getColor(R.color.white))
                termSend.isEnabled = false
                termSend.alpha = 0.55f
            }

            else -> {
                termSend.text = getString(R.string.send)
                termSend.setBackgroundResource(R.drawable.bg_button_primary)
                termSend.setTextColor(getColor(R.color.on_accent))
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
        chip.setTextColor(getColor(if (selected) R.color.primary else R.color.text_secondary))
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
            ForegroundColorSpan(getColor(colorRes)), start, end, Spanned.SPAN_EXCLUSIVE_EXCLUSIVE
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
            termAppend("\n", R.color.text_primary)
        }
    }

    private fun termAppendCommand(shell: String, command: String) {
        termEnsureNewline()
        termAppend(termPrompt(shell) + " ", R.color.primary, bold = true)
        val normalized = command.replace("\r\n", "\n").replace('\r', '\n')
        termAppend("$normalized\n", R.color.text_primary, bold = true)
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
        termAppend(getString(R.string.term_switched, termShellName(normalized)), R.color.text_muted)
        setTermStatus(getString(R.string.term_ready_shell, termShellName(normalized)), R.color.text_secondary)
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
        setTermStatus(getString(R.string.term_sending), R.color.text_secondary)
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
                            R.color.warning
                        )
                        termSetPhase(TERM_PHASE_IDLE)
                        setTermStatus(getString(R.string.term_dry_run_status), R.color.warning)
                        renderTerminal()
                    } else if (value.ok && value.running) {
                        termSetPhase(TERM_PHASE_RUNNING)
                        setTermStatus(getString(R.string.term_running), R.color.cyan)
                        renderTerminal()
                        scheduleTermPoll(TERM_FIRST_POLL_MS)
                    } else {
                        termSetPhase(TERM_PHASE_IDLE)
                        setTermStatus(getString(R.string.term_sent), R.color.text_secondary)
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
                            R.color.warning
                        )
                        setTermStatus(getString(R.string.term_other_running_status), R.color.cyan)
                        renderTerminal()
                        scheduleTermPoll(TERM_FIRST_POLL_MS)
                        return@runOnUiThread
                    }
                    termSetPhase(TERM_PHASE_IDLE)
                    termEnsureNewline()
                    termAppend(getString(R.string.term_send_failed, termErrorMessage(error)), R.color.danger)
                    setTermStatus(getString(R.string.term_send_failed_status), R.color.danger)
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
        setTermStatus(getString(R.string.term_stopping_status), R.color.warning)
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
                        setTermStatus(getString(R.string.term_running), R.color.cyan)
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
                        termAppend(getString(R.string.term_poll_failed, termErrorMessage(error)), R.color.danger)
                        setTermStatus(getString(R.string.term_poll_failed_status), R.color.danger)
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
        if (hasOutput) termAppend(value.output, R.color.text_primary)
        if (value.running) {
            if (termPhase == TERM_PHASE_STOPPING) {
                setTermStatus(getString(R.string.term_stopping_status), R.color.warning)
            } else {
                setTermStatus(getString(R.string.term_running), R.color.cyan)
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
                    R.color.warning
                )
                statusText = getString(R.string.term_dry_run_status)
                statusColor = R.color.warning
            }

            value.timedOut -> {
                termEnsureNewline()
                termAppend(getString(R.string.term_timeout), R.color.danger)
                statusText = getString(R.string.term_timeout_status)
                statusColor = R.color.danger
            }

            value.cancelled -> {
                termEnsureNewline()
                termAppend(getString(R.string.term_cancelled), R.color.warning)
                statusText = getString(R.string.term_cancelled_status)
                statusColor = R.color.warning
            }

            !value.message.isNullOrBlank() -> {
                termEnsureNewline()
                termAppend("[x] ${value.message}\n", R.color.danger)
                statusText = getString(R.string.term_start_failed_status, shellName)
                statusColor = R.color.danger
            }

            value.exitCode != null && value.exitCode != 0 -> {
                termEnsureNewline()
                termAppend(getString(R.string.term_exit_code, value.exitCode), R.color.warning)
                statusText = getString(R.string.term_exit_status, value.exitCode)
                statusColor = R.color.warning
            }

            !value.alive -> {
                termEnsureNewline()
                termAppend(getString(R.string.term_session_ended), R.color.text_muted)
                statusText = getString(R.string.term_session_ended_status)
                statusColor = R.color.primary
            }

            value.exitCode != null -> {
                statusText = getString(R.string.term_done_code, value.exitCode)
                statusColor = R.color.primary
            }

            else -> {
                statusText = getString(R.string.term_done)
                statusColor = R.color.primary
            }
        }
        if (value.truncated) {
            termEnsureNewline()
            termAppend(getString(R.string.term_truncated), R.color.warning)
        }
        termSetPhase(TERM_PHASE_IDLE)
        setTermStatus(statusText, statusColor)
        renderTerminal()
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
