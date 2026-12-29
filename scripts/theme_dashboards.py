"""Per-theme custom dashboard layouts for the PC Remote Android app.

Every theme gets its own `res/layout/view_dashboard_<id>.xml` generated from
the helpers below, matching the reference mock-ups while exposing exactly the
view ids MainActivity binds before it starts polling.
"""

from __future__ import annotations

from pathlib import Path
from xml.sax.saxutils import escape as _esc

ALIASES = {
    "id": "android:id",
    "w": "android:layout_width",
    "h": "android:layout_height",
    "mt": "android:layout_marginTop",
    "mb": "android:layout_marginBottom",
    "ms": "android:layout_marginStart",
    "me": "android:layout_marginEnd",
    "ml": "android:layout_marginLeft",
    "mr": "android:layout_marginRight",
    "weight": "android:layout_weight",
    "gravity": "android:gravity",
    "lg": "android:layout_gravity",
    "orientation": "android:orientation",
    "pad": "android:padding",
    "pads": "android:paddingStart",
    "pade": "android:paddingEnd",
    "padt": "android:paddingTop",
    "padb": "android:paddingBottom",
    "bg": "android:background",
    "text": "android:text",
    "color": "android:textColor",
    "size": "android:textSize",
    "font": "android:fontFamily",
    "src": "android:src",
    "tint": "android:tint",
    "maxlines": "android:maxLines",
    "ellipsize": "android:ellipsize",
    "allcaps": "android:textAllCaps",
    "ltr": "android:layoutDirection",
    "tdir": "android:textDirection",
    "max": "android:max",
    "progress": "android:progress",
    "progressDrawable": "android:progressDrawable",
    "clickable": "android:clickable",
    "focusable": "android:focusable",
    "visibility": "android:visibility",
    "style": "style",
    "minwidth": "android:minWidth",
    "minheight": "android:minHeight",
    "desc": "android:contentDescription",
    "baselineAligned": "android:baselineAligned",
    "clipToPadding": "android:clipToPadding",
    "scrollbars": "android:scrollbars",
    "fillViewport": "android:fillViewport",
    "spacing": "android:letterSpacing",
    "linespacing": "android:lineSpacingExtra",
    "shadowColor": "android:shadowColor",
    "shadowRadius": "android:shadowRadius",
    "shadowDx": "android:shadowDx",
    "shadowDy": "android:shadowDy",
    "textStyle": "android:textStyle",
    "includeFontPadding": "android:includeFontPadding",
    "textDirection": "android:textDirection",
    "layoutDirection": "android:layoutDirection",
    "singleLine": "android:singleLine",
    "inputType": "android:inputType",
    "paddingLeft": "android:paddingLeft",
    "paddingRight": "android:paddingRight",
}


def _attrs(kw: dict) -> str:
    out = []
    for key, value in kw.items():
        if value is None:
            continue
        if key.startswith("android:") or key.startswith("app:") or key.startswith("tools:") or key.startswith("xmlns:"):
            name = key
        else:
            name = ALIASES.get(key, f"android:{key}")
        if isinstance(value, bool):
            value = "true" if value else "false"
        value = str(value)
        if key == "id" and not value.startswith("@"):
            value = f"@+id/{value}"
        elif key == "string":
            name = "android:text"
            value = f"@string/{value}"
        elif key == "font" and not value.startswith("@"):
            value = f"@font/{value}"
        elif key in ("allcaps", "ltr"):
            if key == "ltr" and value == "true":
                value = "ltr"
        out.append(f'android:{name.split(":", 1)[1]}="{_esc(value, {chr(34): "&quot;"})}"' if name.startswith("android:") else f'{name}="{_esc(value, {chr(34): "&quot;"})}"')
    return " ".join(out)


def _render(node, depth=0) -> str:
    tag, attrs, children = node
    pad = "    " * depth
    a = _attrs(attrs)
    head = f"{pad}<{tag}" + (f" {a}" if a else "")
    if children is None:
        return head + " />"
    if isinstance(children, str):
        return f"{head}>{children}</{tag}>"
    body = "\n".join(_render(c, depth + 1) for c in children if c is not None)
    return f"{head}>\n{body}\n{pad}</{tag}>"


# ----------------------------------------------------------------- node helpers

def V(**kw):
    kw.setdefault("w", "wrap_content")
    kw.setdefault("h", "wrap_content")
    return ("View", kw, None)


def TV(text=None, **kw):
    if text is not None:
        kw = {"text": text, **kw}
    # Android's LayoutInflater throws "You must supply a layout_width attribute."
    # for any view that omits these, so never emit a TextView without them.
    kw.setdefault("w", "wrap_content")
    kw.setdefault("h", "wrap_content")
    return ("TextView", kw, None)


def IMG(src, **kw):
    kw.setdefault("desc", "@null")
    kw.setdefault("w", "22dp")
    kw.setdefault("h", "22dp")
    return ("ImageView", {"src": f"@drawable/{src}" if not src.startswith("@") else src, **kw}, None)


def LL(children, **kw):
    kw.setdefault("w", "match_parent")
    kw.setdefault("h", "wrap_content")
    kw.setdefault("orientation", "vertical")
    return ("LinearLayout", kw, [c for c in children if c is not None])


def H(children, **kw):
    kw["orientation"] = "horizontal"
    return LL(children, **kw)


def FRAME(children, **kw):
    kw.setdefault("w", "match_parent")
    kw.setdefault("h", "wrap_content")
    return ("FrameLayout", kw, [c for c in children if c is not None])


def SCROLL(child, **kw):
    kw.setdefault("xmlns:android", "http://schemas.android.com/apk/res/android")
    kw.setdefault("xmlns:app", "http://schemas.android.com/apk/res-auto")
    kw.setdefault("id", "dashboardView")
    kw.setdefault("w", "match_parent")
    kw.setdefault("h", "match_parent")
    kw.setdefault("clipToPadding", False)
    kw.setdefault("scrollbars", "none")
    kw.setdefault("visibility", "gone")
    return ("ScrollView", kw, [child])


def PROG(vid, drawable, h="8dp", **kw):
    kw = {"id": vid, "style": "?android:attr/progressBarStyleHorizontal", "w": "match_parent", "h": h,
          "max": "100", "progress": "0", "progressDrawable": f"@drawable/{drawable}", **kw}
    return ("ProgressBar", kw, None)


def RING(vid, drawable, size="92dp", **kw):
    kw = {"id": vid, "style": "?android:attr/progressBarStyleHorizontal", "w": size, "h": size,
          "max": "100", "progress": "0", "progressDrawable": f"@drawable/{drawable}", **kw}
    return ("com.pcremote.app.ThemedBar", kw, None)


def EQ(vid, drawable, w="96dp", h="72dp", **kw):
    kw = {"id": vid, "style": "?android:attr/progressBarStyleHorizontal", "w": w, "h": h,
          "max": "100", "progress": "0", "progressDrawable": f"@drawable/{drawable}", **kw}
    return ("com.pcremote.app.ThemedBar", kw, None)


def ART(name, w="80dp", h="60dp", **kw):
    return ("com.pcremote.app.ThemeArtView", {"app:ta_art": name, "w": w, "h": h, **kw}, None)


def HLINE(color="?attr/stroke", h="1dp", **kw):
    return V(w="match_parent", h=h, bg=color, **kw)


def SPACER(h="10dp"):
    return V(w="match_parent", h=h)


def DOT(bg="bg_dot_online", size="8dp", **kw):
    return V(w=size, h=size, bg=f"@drawable/{bg}", **kw)


def LABEL(string=None, text=None, size="9.5sp", color="?attr/text_muted", **kw):
    kw.setdefault("font", "jbmono_bold")
    kw.setdefault("allcaps", True)
    kw.setdefault("maxlines", "1")
    kw.setdefault("w", "wrap_content")
    kw.setdefault("h", "wrap_content")
    if string is not None:
        kw["string"] = string
    else:
        kw["text"] = text or ""
    kw.setdefault("size", size)
    kw.setdefault("color", color)
    return TV(**kw)


def TEMP_CHIP(suffix, chip_bg="bg_chip_emerald", text_color="?attr/emerald_bright", **kw):
    """Temperature pill: container id + icon id + value id (hidden by default)."""
    return H(
        [
            IMG("ic_thermo", id=f"dash{suffix}TempIcon", w="11dp", h="11dp", tint=text_color),
            TV(id=f"dash{suffix}Temp", font="jbmono_bold", size="10.5sp", color=text_color, ms="3dp",
               maxlines=1, w="wrap_content", h="wrap_content"),
        ],
        id=f"dash{suffix}TempChip", w="wrap_content", h="wrap_content", ms="7dp",
        bg=f"@drawable/{chip_bg}", gravity="center_vertical", pads="6dp", padt="2dp", pade="7dp", padb="2dp",
        visibility="gone", **kw,
    )


def BATTERY_CHIP(**kw):
    kw = {"id": "dashBatteryChip", "w": "wrap_content", "h": "wrap_content", "bg": "@drawable/bg_chip_emerald",
          "font": "jbmono_bold", "size": "10.5sp", "color": "?attr/emerald_bright", "text": "—",
          "pads": "8dp", "padt": "3dp", "pade": "8dp", "padb": "3dp", "maxlines": "1", **kw}
    return TV(**kw)


def VALUE(vid, size="12sp", color="?attr/text_primary", font="jbmono_bold", **kw):
    kw = {"id": vid, "w": "match_parent", "h": "wrap_content", "font": font, "size": size, "color": color,
          "text": "—", "maxlines": "1", "ellipsize": "end", **kw}
    return TV(**kw)


def POWER_BTN(vid, role_bg, icon, string, text_color, icon_color=None, font="jbmono_bold",
              size="11sp", allcaps=True, pad="12dp", **kw):
    icon_color = icon_color or text_color
    return H(
        [
            IMG(icon, w="18dp", h="18dp", tint=icon_color),
            TV(string=string, w="0dp", h="wrap_content", weight="1", ms="7dp", ellipsize="end",
               maxlines=1, color=text_color, size=size, font=font, allcaps=allcaps),
        ],
        id=vid, w="0dp", h="wrap_content", weight="1", bg=f"@drawable/{role_bg}", clickable=True,
        focusable=True, gravity="center_vertical", orientation="horizontal", pad=pad, **kw,
    )


def POWER_GRID(buttons, gap="5dp", row_gap="9dp"):
    """2x2 grid of power buttons."""
    top = H(buttons[:2], w="match_parent", baselineAligned=False)
    if buttons[0][1].get("me") is None:
        buttons[0][1]["me"] = gap
    if buttons[1][1].get("ms") is None:
        buttons[1][1]["ms"] = gap
    bottom = H(buttons[2:], w="match_parent", baselineAligned=False, mt=row_gap)
    if buttons[2][1].get("me") is None:
        buttons[2][1]["me"] = gap
    if buttons[3][1].get("ms") is None:
        buttons[3][1]["ms"] = gap
    return [top, bottom]


def mini_info_col(label, value_id, weight="1", value_size="11.5sp", label_size="9sp", **kw):
    return LL(
        [
            LABEL(string=label, size=label_size),
            VALUE(value_id, size=value_size, mt="2dp"),
        ],
        w="0dp", h="wrap_content", weight=weight, **kw,
    )


# ============================================================ 1. Obsidian (default)

def dash_obsidian():
    def stat_card(vid, label, model_id, value_id, bar_id, sub_id, temp, tile_bg, tile_icon, tile_tint, bar_drawable, card_bg="bg_card", extra=None):
        header = H(
            [
                IMG(tile_icon, w="38dp", h="38dp", bg=f"@drawable/{tile_bg}", tint=tile_tint, pad="9dp"),
                LL(
                    [
                        H([LABEL(string=label, size="12sp", color="?attr/text_secondary", font="cairo_regular", allcaps=False), temp],
                          w="match_parent", gravity="center_vertical"),
                        TV(id=model_id, text="—", w="match_parent", h="wrap_content", mt="1dp", ellipsize="end",
                           maxlines=1, color="?attr/text_primary", size="13sp", font="cairo_bold"),
                    ],
                    w="0dp", h="wrap_content", ms="10dp", weight="1",
                ),
                TV(id=value_id, text="—", font="jbmono_bold", size="24sp", color="?attr/text_primary",
                   ms="8dp", w="wrap_content", h="wrap_content"),
            ],
            w="match_parent", gravity="center_vertical",
        )
        kids = [header, PROG(bar_id, bar_drawable, h="8dp", mt="12dp"),
                TV(id=sub_id, text="—", w="match_parent", h="wrap_content", mt="8dp", ellipsize="end",
                   maxlines=1, color="?attr/text_muted", size="11.5sp")]
        return LL(kids, w="match_parent", h="wrap_content", mt="12dp", bg=f"@drawable/{card_bg}", pad="16dp")

    gpu = stat_card("dashGpuCard", "dash_gpu", "dashGpuName", "dashGpu", "dashGpuBar", "dashGpuSub",
                    TEMP_CHIP("Gpu", "bg_chip_sky", "?attr/cyan"), "bg_circle_sky", "ic_gpu", "?attr/cyan", "progress_cyan")
    # GPU card ids live on the card itself.
    gpu[1]["id"] = "dashGpuCard"
    gpu[1]["visibility"] = "gone"

    ram = LL(
        [
            H(
                [
                    IMG("ic_memory", w="38dp", h="38dp", bg="@drawable/bg_circle_cyan", tint="?attr/primary", pad="9dp"),
                    LL([LABEL(string="dash_memory", size="12sp", color="?attr/text_secondary", font="cairo_regular", allcaps=False)],
                       w="0dp", h="wrap_content", ms="10dp", weight="1"),
                    TV(id="dashRam", text="—", font="jbmono_bold", size="24sp", color="?attr/text_primary", ms="8dp"),
                ],
                w="match_parent", gravity="center_vertical",
            ),
            PROG("dashRamBar", "progress_emerald", h="8dp", mt="12dp"),
            TV(id="dashRamSub", text="—", w="match_parent", h="wrap_content", mt="8dp", ellipsize="end",
               maxlines=1, color="?attr/text_muted", size="11.5sp"),
        ],
        w="match_parent", h="wrap_content", mt="12dp", bg="@drawable/bg_card", pad="16dp",
    )

    device = LL(
        [
            H(
                [
                    IMG("ic_monitor", w="42dp", h="42dp", bg="@drawable/bg_circle_cyan", tint="?attr/primary", pad="10dp"),
                    LL(
                        [
                            TV(id="dashHostname", string="default_host", w="match_parent", h="wrap_content", ellipsize="end",
                               font="jbmono_bold", gravity="start", ltr="true", maxlines=1, color="?attr/text_primary",
                               tdir="ltr", size="18sp"),
                            TV(id="dashOs", text="—", w="match_parent", h="wrap_content", mt="2dp", ellipsize="end",
                               maxlines=1, color="?attr/text_secondary", size="12.5sp"),
                        ],
                        w="0dp", h="wrap_content", ms="12dp", weight="1",
                    ),
                    BATTERY_CHIP(ms="8dp"),
                ],
                w="match_parent", gravity="center_vertical",
            ),
            H(
                [
                    LL([LABEL(string="dash_uptime", size="10.5sp", font="cairo_regular", allcaps=False), VALUE("dashUptime", size="12sp", font="cairo_bold", mt="3dp")],
                       w="0dp", h="wrap_content", me="5dp", weight="1", bg="@drawable/bg_card_soft", pad="10dp"),
                    LL([LABEL(string="dash_user", size="10.5sp", font="cairo_regular", allcaps=False), VALUE("dashUser", size="12sp", font="cairo_bold", mt="3dp")],
                       w="0dp", h="wrap_content", ms="5dp", me="5dp", weight="1", bg="@drawable/bg_card_soft", pad="10dp"),
                    LL([LABEL(string="dash_battery", size="10.5sp", font="cairo_regular", allcaps=False), TV(id="dashBattery", text="—", w="match_parent", h="wrap_content", mt="3dp", ellipsize="end", maxlines=1, color="?attr/text_primary", size="12sp", font="cairo_bold")],
                       w="0dp", h="wrap_content", ms="5dp", weight="1", bg="@drawable/bg_card_soft", pad="10dp"),
                ],
                w="match_parent", mt="14dp", baselineAligned=False,
            ),
        ],
        w="match_parent", h="wrap_content", bg="@drawable/bg_card", pad="16dp",
    )

    cpu = stat_card("dashCpuCard", "dash_cpu", "dashCpuModel", "dashCpu", "dashCpuBar", "dashCpuSub",
                    TEMP_CHIP("Cpu", "bg_chip_emerald", "?attr/emerald_bright"), "bg_circle_green", "ic_cpu",
                    "?attr/emerald_bright", "progress_cyan")
    cpu[1].pop("id", None)
    cpu[1]["mt"] = "12dp"

    power_btns = [
        POWER_BTN("btnShutdown", "bg_power_danger", "ic_power", "power_shutdown", "?attr/danger", font="cairo_bold", size="12.5sp", allcaps=False, pad="13dp"),
        POWER_BTN("btnRestart", "bg_power_warning", "ic_restart", "power_restart", "?attr/warning", font="cairo_bold", size="12.5sp", allcaps=False, pad="13dp"),
        POWER_BTN("btnLock", "bg_power_sky", "ic_lock", "power_lock", "?attr/cyan", font="cairo_bold", size="12.5sp", allcaps=False, pad="13dp"),
        POWER_BTN("btnCancelShutdown", "bg_power_neutral", "ic_cancel", "power_cancel", "?attr/text_primary", font="cairo_bold", size="12.5sp", allcaps=False, pad="13dp"),
    ]
    power = [
        TV(string="dash_power_title", w="wrap_content", h="wrap_content", mt="18dp", color="?attr/text_primary", size="15sp", font="cairo_bold"),
        TV(string="dash_power_hint", w="match_parent", h="wrap_content", mt="2dp", color="?attr/text_muted", size="11.5sp"),
        *POWER_GRID(power_btns, gap="5dp", row_gap="10dp"),
    ]
    power[2][1]["mt"] = "10dp"

    root = LL([device, cpu, gpu, ram, *power], w="match_parent", h="wrap_content",
              pads="14dp", padt="12dp", pade="14dp", padb="26dp")
    return SCROLL(root)


# ============================================================== 2. Matrix HUD

def dash_matrix():
    def label_row(string, temp):
        return H([LABEL(string=string, size="11.5sp", color="?attr/primary", font="jbmono_bold", allcaps=False), temp],
                 w="match_parent", gravity="center_vertical")

    def stat_card(vid, label, model_id, value_id, bar_id, sub_id, temp, bar_drawable, card_id=None):
        attrs = dict(w="match_parent", h="wrap_content", mt="12dp", bg="@drawable/bg_card", pad="14dp")
        if card_id:
            attrs["id"] = card_id
        return LL(
            [
                label_row(label, temp),
                TV(id=model_id, text="—", w="match_parent", h="wrap_content", mt="6dp", ellipsize="end",
                   maxlines=1, color="?attr/text_secondary", size="11.5sp", font="jbmono_regular", ltr="true"),
                TV(id=value_id, text="—", font="jbmono_bold", size="27sp", color="?attr/text_primary",
                   w="wrap_content", h="wrap_content", mt="2dp"),
                PROG(bar_id, bar_drawable, h="12dp", mt="10dp"),
                TV(id=sub_id, text="—", w="match_parent", h="wrap_content", mt="8dp", ellipsize="end",
                   maxlines=1, color="?attr/text_muted", size="10.5sp", font="jbmono_regular"),
            ],
            **attrs,
        )

    header = LL(
        [
            H(
                [
                    DOT("bg_dot_online", "7dp"),
                    TV(text="[ONLINE: ACTIVE]", color="?attr/primary", size="11sp", font="jbmono_bold", ms="6dp",
                       w="wrap_content", h="wrap_content", allcaps=True, spacing="0.06"),
                    TV(text="NODE // LOCAL", color="?attr/text_muted", size="9sp", font="jbmono_bold", ms="0dp",
                       w="0dp", h="wrap_content", weight="1", gravity="end", allcaps=True),
                ],
                w="match_parent", gravity="center_vertical",
            ),
            TV(id="dashHostname", string="default_host", w="match_parent", h="wrap_content", mt="7dp", ellipsize="end",
               maxlines=1, color="?attr/text_primary", size="27sp", font="jbmono_bold", allcaps=True, ltr="true", tdir="ltr"),
            TV(id="dashOs", text="—", w="match_parent", h="wrap_content", mt="2dp", ellipsize="end", maxlines=1,
               color="?attr/text_muted", size="10.5sp", font="jbmono_regular"),
        ],
        w="match_parent", h="wrap_content",
    )

    info = LL(
        [
            H(
                [
                    LABEL(text="SYS_INFO // NODE", size="9.5sp", color="?attr/primary"),
                    TV(text="  //  ", color="?attr/text_muted", size="9.5sp", font="jbmono_bold"),
                    LABEL(string="dash_os", size="9.5sp", color="?attr/text_muted"),
                    BATTERY_CHIP(ms="0dp", lg="end", w="wrap_content"),
                ],
                w="match_parent", gravity="center_vertical",
            ),
            HLINE("?attr/stroke", "1dp", mt="9dp"),
            H(
                [
                    mini_info_col("dash_uptime", "dashUptime", me="8dp"),
                    mini_info_col("dash_user", "dashUser", ms="8dp", me="8dp"),
                    mini_info_col("dash_battery", "dashBattery", ms="8dp"),
                ],
                w="match_parent", mt="10dp", baselineAligned=False,
            ),
        ],
        w="match_parent", h="wrap_content", mt="12dp", bg="@drawable/bg_card", pad="14dp",
    )
    cpu = stat_card("dashCpuCard", "lbl_cpu_matrix", "dashCpuModel", "dashCpu", "dashCpuBar", "dashCpuSub",
                    TEMP_CHIP("Cpu", "bg_chip_emerald", "?attr/emerald_bright"), "progress_emerald")
    cpu[1].pop("id", None)
    gpu = stat_card("dashGpuCard", "lbl_gpu_matrix", "dashGpuName", "dashGpu", "dashGpuBar", "dashGpuSub",
                    TEMP_CHIP("Gpu", "bg_chip_sky", "?attr/cyan"), "progress_cyan", card_id="dashGpuCard")
    gpu[1]["visibility"] = "gone"
    ram = LL(
        [
            H([LABEL(string="lbl_ram_matrix", size="11.5sp", color="?attr/warning", font="jbmono_bold", allcaps=False),
                TV(text="  //  MEMORY", color="?attr/text_muted", size="9.5sp", font="jbmono_bold")],
              w="match_parent", gravity="center_vertical"),
            TV(id="dashRam", text="—", font="jbmono_bold", size="27sp", color="?attr/text_primary", mt="2dp", w="wrap_content", h="wrap_content"),
            PROG("dashRamBar", "progress_amber", h="12dp", mt="10dp"),
            TV(id="dashRamSub", text="—", w="match_parent", h="wrap_content", mt="8dp", ellipsize="end", maxlines=1,
               color="?attr/text_muted", size="10.5sp", font="jbmono_regular"),
        ],
        w="match_parent", h="wrap_content", mt="12dp", bg="@drawable/bg_card", pad="14dp",
    )

    btns = [
        POWER_BTN("btnShutdown", "bg_power_danger", "ic_power", "power_shutdown", "?attr/white", pad="12dp"),
        POWER_BTN("btnRestart", "bg_power_warning", "ic_restart", "power_restart", "?attr/white", pad="12dp"),
        POWER_BTN("btnLock", "bg_power_emerald", "ic_lock", "power_lock", "?attr/white", pad="12dp"),
        POWER_BTN("btnCancelShutdown", "bg_power_neutral", "ic_cancel", "power_cancel", "?attr/text_primary", pad="12dp"),
    ]
    power = [
        TV(text="POWER_CONTROL //", color="?attr/primary", size="11sp", font="jbmono_bold", mt="18dp", spacing="0.06", w="wrap_content", h="wrap_content"),
        TV(id=None, string="dash_power_hint", w="match_parent", h="wrap_content", mt="2dp", color="?attr/text_muted", size="10sp", font="jbmono_regular"),
        *POWER_GRID(btns, gap="6dp", row_gap="9dp"),
    ]
    power[2][1]["mt"] = "10dp"

    root = LL([header, info, cpu, gpu, ram, *power], w="match_parent", h="wrap_content",
              pads="14dp", padt="12dp", pade="14dp", padb="26dp")
    return SCROLL(root)


# ============================================================ 3. Aurora Glass

def dash_glass():
    def stat(vid, label, icon, model_id, value_id, bar_id, sub_id, temp, tile, tint, ring_drawable, card_bg="bg_card", card_id=None):
        attrs = dict(w="match_parent", h="wrap_content", mt="14dp", bg=f"@drawable/{card_bg}", pad="16dp")
        if card_id:
            attrs["id"] = card_id
        return LL(
            [
                H(
                    [
                        IMG(icon, w="42dp", h="42dp", bg=f"@drawable/{tile}", tint=tint, pad="10dp"),
                        LL(
                            [
                                H([LABEL(string=label, size="12sp", color="?attr/text_secondary", font="cairo_semibold", allcaps=False), temp],
                                  w="match_parent", gravity="center_vertical"),
                                TV(id=model_id, text="—", w="match_parent", h="wrap_content", mt="1dp", ellipsize="end",
                                   maxlines=1, color="?attr/text_primary", size="13sp", font="cairo_bold"),
                            ],
                            w="0dp", h="wrap_content", ms="11dp", weight="1",
                        ),
                        # hidden big % (the ring prints it) keeps the binding contract
                        TV(id=value_id, text="—", font="jbmono_bold", size="1sp", color="?attr/text_primary",
                           visibility="gone", w="wrap_content", h="wrap_content"),
                        RING(bar_id, ring_drawable, "78dp"),
                    ],
                    w="match_parent", gravity="center_vertical",
                ),
                TV(id=sub_id, text="—", w="match_parent", h="wrap_content", mt="8dp", ellipsize="end",
                   maxlines=1, color="?attr/text_muted", size="11.5sp"),
            ],
            **attrs,
        )

    device = LL(
        [
            H(
                [
                    IMG("ic_monitor", w="44dp", h="44dp", bg="@drawable/bg_circle_cyan", tint="?attr/cyan", pad="11dp"),
                    LL(
                        [
                            TV(id="dashHostname", string="default_host", w="match_parent", h="wrap_content", ellipsize="end",
                               font="jbmono_bold", maxlines=1, color="?attr/text_primary", size="17sp", ltr="true", tdir="ltr"),
                            TV(id="dashOs", text="—", w="match_parent", h="wrap_content", mt="2dp", ellipsize="end",
                               maxlines=1, color="?attr/text_secondary", size="11.5sp"),
                        ],
                        w="0dp", h="wrap_content", ms="12dp", weight="1",
                    ),
                    BATTERY_CHIP(ms="6dp", bg="@drawable/bg_chip_emerald"),
                ],
                w="match_parent", gravity="center_vertical",
            ),
            H(
                [
                    LL([LABEL(string="dash_uptime", size="10sp", font="cairo_regular", allcaps=False), VALUE("dashUptime", size="12sp", font="cairo_bold", mt="3dp")],
                       w="0dp", h="wrap_content", me="4dp", weight="1", bg="@drawable/bg_card_soft", pad="10dp"),
                    LL([LABEL(string="dash_user", size="10sp", font="cairo_regular", allcaps=False), VALUE("dashUser", size="12sp", font="cairo_bold", mt="3dp")],
                       w="0dp", h="wrap_content", ms="4dp", me="4dp", weight="1", bg="@drawable/bg_card_soft", pad="10dp"),
                    LL([LABEL(string="dash_battery", size="10sp", font="cairo_regular", allcaps=False), TV(id="dashBattery", text="—", w="match_parent", h="wrap_content", mt="3dp", ellipsize="end", maxlines=1, color="?attr/text_primary", size="12sp", font="cairo_bold")],
                       w="0dp", h="wrap_content", ms="4dp", weight="1", bg="@drawable/bg_card_soft", pad="10dp"),
                ],
                w="match_parent", mt="14dp", baselineAligned=False,
            ),
        ],
        w="match_parent", h="wrap_content", bg="@drawable/bg_card", pad="16dp",
    )

    cpu = stat("dashCpuCard", "dash_cpu", "ic_cpu", "dashCpuModel", "dashCpu", "dashCpuBar", "dashCpuSub",
               TEMP_CHIP("Cpu", "bg_chip_emerald", "?attr/emerald_bright"), "bg_circle_green", "?attr/emerald_bright", "progress_ring_cyan")
    cpu[1].pop("id", None)
    gpu = stat("dashGpuCard", "dash_gpu", "ic_gpu", "dashGpuName", "dashGpu", "dashGpuBar", "dashGpuSub",
               TEMP_CHIP("Gpu", "bg_chip_sky", "?attr/cyan"), "bg_circle_sky", "?attr/cyan", "progress_ring_emerald", card_id="dashGpuCard")
    gpu[1]["visibility"] = "gone"
    ram = LL(
        [
            H(
                [
                    IMG("ic_memory", w="42dp", h="42dp", bg="@drawable/bg_circle_cyan", tint="?attr/primary", pad="10dp"),
                    LL(
                        [
                            LABEL(string="dash_memory", size="12sp", color="?attr/text_secondary", font="cairo_semibold", allcaps=False),
                            TV(id="dashRam", text="—", font="jbmono_bold", size="1sp", color="?attr/text_primary", visibility="gone", w="wrap_content", h="wrap_content"),
                        ],
                        w="0dp", h="wrap_content", ms="11dp", weight="1",
                    ),
                    RING("dashRamBar", "progress_ring_amber", "78dp"),
                ],
                w="match_parent", gravity="center_vertical",
            ),
            TV(id="dashRamSub", text="—", w="match_parent", h="wrap_content", mt="8dp", ellipsize="end",
               maxlines=1, color="?attr/text_muted", size="11.5sp"),
        ],
        w="match_parent", h="wrap_content", mt="14dp", bg="@drawable/bg_card", pad="16dp",
    )

    btns = [
        POWER_BTN("btnShutdown", "bg_power_danger", "ic_power", "power_shutdown", "?attr/white", font="cairo_bold", size="12sp", allcaps=False, pad="13dp"),
        POWER_BTN("btnRestart", "bg_power_warning", "ic_restart", "power_restart", "?attr/on_accent", font="cairo_bold", size="12sp", allcaps=False, pad="13dp"),
        POWER_BTN("btnLock", "bg_power_sky", "ic_lock", "power_lock", "?attr/on_accent", font="cairo_bold", size="12sp", allcaps=False, pad="13dp"),
        POWER_BTN("btnCancelShutdown", "bg_power_neutral", "ic_cancel", "power_cancel", "?attr/text_primary", font="cairo_bold", size="12sp", allcaps=False, pad="13dp"),
    ]
    power = [
        TV(string="dash_power_title", w="wrap_content", h="wrap_content", mt="18dp", color="?attr/text_primary", size="15sp", font="cairo_bold"),
        TV(string="dash_power_hint", w="match_parent", h="wrap_content", mt="2dp", color="?attr/text_muted", size="11.5sp"),
        *POWER_GRID(btns, gap="7dp", row_gap="9dp"),
    ]
    power[2][1]["mt"] = "10dp"

    root = LL([device, cpu, gpu, ram, *power], w="match_parent", h="wrap_content",
              pads="16dp", padt="14dp", pade="16dp", padb="26dp")
    return SCROLL(root)


# ============================================================== 4. Retro DOS

def dash_dos():
    def stat(vid, label, model_id, value_id, bar_id, sub_id, temp, bar_drawable, card_id=None):
        attrs = dict(w="match_parent", h="wrap_content", mt="12dp", bg="@drawable/bg_card", pad="14dp")
        if card_id:
            attrs["id"] = card_id
        return LL(
            [
                H([TV(string=label, color="?attr/text_primary", size="13sp", font="jbmono_bold", w="wrap_content", h="wrap_content"), temp],
                  w="match_parent", gravity="center_vertical"),
                TV(id=model_id, text="—", w="match_parent", h="wrap_content", mt="4dp", ellipsize="end", maxlines=1,
                   color="?attr/text_secondary", size="11sp", font="jbmono_regular", ltr="true"),
                H(
                    [
                        TV(id=value_id, text="—", font="jbmono_bold", size="26sp", color="?attr/text_primary", w="wrap_content", h="wrap_content"),
                        PROG(bar_id, bar_drawable, h="14dp", mt="0dp", w="0dp", weight="1", ms="10dp"),
                    ],
                    w="match_parent", mt="10dp", gravity="center_vertical",
                ),
                TV(id=sub_id, text="—", w="match_parent", h="wrap_content", mt="9dp", ellipsize="end", maxlines=1,
                   color="?attr/text_muted", size="10.5sp", font="jbmono_regular"),
            ],
            **attrs,
        )

    header = LL(
        [
            H(
                [
                    DOT("bg_dot_online", "9dp"),
                    TV(text=" ONLINE", color="?attr/emerald_bright", size="13sp", font="jbmono_bold", w="wrap_content", h="wrap_content"),
                    TV(text="  |  ", color="?attr/text_muted", size="13sp", font="jbmono_bold", w="wrap_content", h="wrap_content"),
                    TV(id="dashHostname", string="default_host", w="0dp", h="wrap_content", weight="1", ellipsize="end", maxlines=1,
                       color="?attr/text_primary", size="19sp", font="jbmono_bold", allcaps=True, ltr="true", tdir="ltr"),
                ],
                w="match_parent", gravity="center_vertical", bg="@drawable/bg_card_soft", pad="12dp",
            ),
        ],
        w="match_parent",
    )

    info = LL(
        [
            H(
                [
                    TV(text="[OS: ", color="?attr/text_muted", size="12sp", font="jbmono_bold", w="wrap_content", h="wrap_content"),
                    TV(id="dashOs", text="—", color="?attr/text_primary", size="12sp", font="jbmono_bold", w="0dp", h="wrap_content", weight="1", ellipsize="end", maxlines=1),
                    TV(text="]", color="?attr/text_muted", size="12sp", font="jbmono_bold", w="wrap_content", h="wrap_content"),
                    BATTERY_CHIP(ms="8dp"),
                ],
                w="match_parent", gravity="center_vertical",
            ),
            HLINE("?attr/stroke", "1dp", mt="10dp"),
            H(
                [
                    mini_info_col("dash_uptime", "dashUptime", me="6dp", value_size="11.5sp"),
                    mini_info_col("dash_user", "dashUser", ms="6dp", me="6dp", value_size="11.5sp"),
                    mini_info_col("dash_battery", "dashBattery", ms="6dp", value_size="11.5sp"),
                ],
                w="match_parent", mt="10dp", baselineAligned=False,
            ),
        ],
        w="match_parent", h="wrap_content", mt="12dp", bg="@drawable/bg_screen", pad="14dp",
    )

    cpu = stat("dashCpuCard", "lbl_cpu_dos", "dashCpuModel", "dashCpu", "dashCpuBar", "dashCpuSub",
               TEMP_CHIP("Cpu", "bg_chip_emerald", "?attr/emerald_bright"), "progress_bar")
    cpu[1].pop("id", None)
    gpu = stat("dashGpuCard", "lbl_gpu_dos", "dashGpuName", "dashGpu", "dashGpuBar", "dashGpuSub",
               TEMP_CHIP("Gpu", "bg_chip_sky", "?attr/cyan"), "progress_cyan", card_id="dashGpuCard")
    gpu[1]["visibility"] = "gone"
    ram = LL(
        [
            H([TV(string="lbl_ram_dos", color="?attr/text_primary", size="13sp", font="jbmono_bold", w="wrap_content", h="wrap_content")],
              w="match_parent", gravity="center_vertical"),
            H(
                [
                    TV(id="dashRam", text="—", font="jbmono_bold", size="26sp", color="?attr/text_primary", w="wrap_content", h="wrap_content"),
                    PROG("dashRamBar", "progress_amber", h="14dp", mt="0dp", w="0dp", weight="1", ms="10dp"),
                ],
                w="match_parent", mt="10dp", gravity="center_vertical",
            ),
            TV(id="dashRamSub", text="—", w="match_parent", h="wrap_content", mt="9dp", ellipsize="end", maxlines=1,
               color="?attr/text_muted", size="10.5sp", font="jbmono_regular"),
        ],
        w="match_parent", h="wrap_content", mt="12dp", bg="@drawable/bg_card", pad="14dp",
    )

    btns = [
        POWER_BTN("btnShutdown", "bg_power_danger", "ic_power", "power_shutdown", "?attr/white", pad="12dp"),
        POWER_BTN("btnRestart", "bg_power_warning", "ic_restart", "power_restart", "?attr/on_accent", pad="12dp"),
        POWER_BTN("btnLock", "bg_power_sky", "ic_lock", "power_lock", "?attr/on_accent", pad="12dp"),
        POWER_BTN("btnCancelShutdown", "bg_power_neutral", "ic_cancel", "power_cancel", "?attr/text_primary", pad="12dp"),
    ]
    power = [
        TV(string="dash_power_title", w="wrap_content", h="wrap_content", mt="18dp", color="?attr/primary", size="13sp", font="jbmono_bold", allcaps=True),
        TV(string="dash_power_hint", w="match_parent", h="wrap_content", mt="2dp", color="?attr/text_muted", size="10.5sp", font="jbmono_regular"),
        *POWER_GRID(btns, gap="8dp", row_gap="10dp"),
    ]
    power[2][1]["mt"] = "10dp"

    root = LL([header, info, cpu, gpu, ram, *power], w="match_parent", h="wrap_content",
              pads="12dp", padt="12dp", pade="12dp", padb="26dp")
    return SCROLL(root)


# ============================================================= 5. Pixel Grid

def dash_pixel():
    def stat(label, model_id, value_id, bar_id, sub_id, temp, bar_drawable, card_id=None, card_bg="bg_card"):
        attrs = dict(w="match_parent", h="wrap_content", mt="12dp", bg=f"@drawable/{card_bg}", pad="14dp")
        if card_id:
            attrs["id"] = card_id
        return LL(
            [
                H([LABEL(string=label, size="12sp", color="?attr/primary", font="jbmono_bold", allcaps=False), temp],
                  w="match_parent", gravity="center_vertical"),
                TV(id=model_id, text="—", w="match_parent", h="wrap_content", mt="5dp", ellipsize="end", maxlines=1,
                   color="?attr/text_secondary", size="11sp", font="jbmono_regular"),
                TV(id=value_id, text="—", font="jbmono_bold", size="30sp", color="?attr/text_primary",
                   mt="2dp", w="wrap_content", h="wrap_content"),
                PROG(bar_id, bar_drawable, h="10dp", mt="10dp"),
                TV(id=sub_id, text="—", w="match_parent", h="wrap_content", mt="8dp", ellipsize="end", maxlines=1,
                   color="?attr/text_muted", size="10.5sp", font="jbmono_regular"),
            ],
            **attrs,
        )

    header = LL(
        [
            H(
                [
                    DOT("bg_dot_online", "7dp"),
                    TV(text="ONLINE // NODE_01", color="?attr/primary", size="11.5sp", font="jbmono_bold", ms="6dp",
                       w="wrap_content", h="wrap_content", spacing="0.08"),
                    TV(text="SYS_OK", color="?attr/text_muted", size="10sp", font="jbmono_bold", w="0dp", h="wrap_content",
                       weight="1", gravity="end"),
                ],
                w="match_parent", gravity="center_vertical", pad="14dp", padt="12dp", pade="14dp", padb="0dp",
            ),
            H(
                [
                    LL(
                        [
                            TV(id="dashHostname", string="default_host", w="match_parent", h="wrap_content", ellipsize="end",
                               maxlines=1, color="?attr/text_primary", size="21sp", font="jbmono_bold", allcaps=True, ltr="true", tdir="ltr"),
                            TV(id="dashOs", text="—", w="match_parent", h="wrap_content", mt="3dp", ellipsize="end",
                               maxlines=1, color="?attr/text_secondary", size="11sp", font="jbmono_regular"),
                        ],
                        w="0dp", h="wrap_content", weight="1",
                    ),
                    ART("pixel_block", "86dp", "54dp", ms="8dp"),
                ],
                w="match_parent", gravity="center_vertical",
            ),
            H(
                [
                    LL([LABEL(string="dash_uptime", size="9sp"), VALUE("dashUptime", size="11.5sp", mt="3dp")],
                       w="0dp", h="wrap_content", me="4dp", weight="1", bg="@drawable/bg_card_soft", pad="10dp"),
                    LL([LABEL(string="dash_user", size="9sp"), VALUE("dashUser", size="11.5sp", mt="3dp")],
                       w="0dp", h="wrap_content", ms="4dp", me="4dp", weight="1", bg="@drawable/bg_card_soft", pad="10dp"),
                    LL([H([LABEL(string="dash_battery", size="9sp"), BATTERY_CHIP(ms="0dp", w="wrap_content", lg="end", size="9sp", pads="5dp", padt="1dp", pade="5dp", padb="1dp")], w="match_parent", gravity="center_vertical"),
                        TV(id="dashBattery", text="—", w="match_parent", h="wrap_content", mt="3dp", ellipsize="end", maxlines=1, color="?attr/text_primary", size="11.5sp", font="jbmono_bold")],
                       w="0dp", h="wrap_content", ms="4dp", weight="1", bg="@drawable/bg_card_soft", pad="10dp"),
                ],
                w="match_parent", mt="10dp", baselineAligned=False,
            ),
        ],
        w="match_parent", h="wrap_content", bg="@drawable/bg_card", pad="14dp",
    )

    cpu = stat("lbl_cpu_pixel", "dashCpuModel", "dashCpu", "dashCpuBar", "dashCpuSub",
               TEMP_CHIP("Cpu", "bg_chip_emerald", "?attr/emerald_bright"), "progress_cyan")
    gpu = stat("lbl_gpu_pixel", "dashGpuName", "dashGpu", "dashGpuBar", "dashGpuSub",
               TEMP_CHIP("Gpu", "bg_chip_sky", "?attr/cyan"), "progress_cyan", card_id="dashGpuCard")
    gpu[1]["visibility"] = "gone"
    ram = stat("lbl_ram_pixel", None, "dashRam", "dashRamBar", "dashRamSub", None, "progress_amber", card_bg="bg_card_amber")
    # RAM has no model line: drop the placeholder model TextView.
    ram[2][:] = [c for c in ram[2] if not (c[0] == "TextView" and c[1].get("id") is None and c[1].get("text") == "—")]

    btns = [
        POWER_BTN("btnShutdown", "bg_power_danger", "ic_power", "power_shutdown", "?attr/white", pad="12dp"),
        POWER_BTN("btnRestart", "bg_power_warning", "ic_restart", "power_restart", "?attr/warning", pad="12dp"),
        POWER_BTN("btnLock", "bg_power_sky", "ic_lock", "power_lock", "?attr/cyan", pad="12dp"),
        POWER_BTN("btnCancelShutdown", "bg_power_neutral", "ic_cancel", "power_cancel", "?attr/text_primary", pad="12dp"),
    ]
    power = [
        LABEL(string="dash_power_title", size="11.5sp", color="?attr/primary", font="jbmono_bold", mt="18dp"),
        TV(string="dash_power_hint", w="match_parent", h="wrap_content", mt="2dp", color="?attr/text_muted", size="10sp", font="jbmono_regular"),
        *POWER_GRID(btns, gap="7dp", row_gap="10dp"),
    ]
    power[2][1]["mt"] = "10dp"

    root = LL([header, cpu, gpu, ram, *power], w="match_parent", h="wrap_content",
              pads="14dp", padt="12dp", pade="14dp", padb="26dp")
    return SCROLL(root)


# =========================================================== 6. Tactical HUD

def dash_tactical():
    def stat(label, icon, tile_bg, tint, model_id, value_id, bar_id, sub_id, temp, bar_drawable, card_id=None, card_bg="bg_card"):
        attrs = dict(w="match_parent", h="wrap_content", mt="12dp", bg=f"@drawable/{card_bg}", pad="14dp")
        if card_id:
            attrs["id"] = card_id
        return LL(
            [
                H(
                    [
                        IMG(icon, w="36dp", h="36dp", bg=f"@drawable/{tile_bg}", tint=tint, pad="8dp"),
                        LL(
                            [
                                H([LABEL(string=label, size="11sp", color="?attr/primary", font="jbmono_bold", allcaps=False), temp],
                                  w="match_parent", gravity="center_vertical"),
                                TV(id=model_id, text="—", w="match_parent", h="wrap_content", mt="1dp", ellipsize="end",
                                   maxlines=1, color="?attr/text_primary", size="12.5sp", font="cairo_bold"),
                            ],
                            w="0dp", h="wrap_content", ms="10dp", weight="1",
                        ),
                        TV(id=value_id, text="—", font="jbmono_bold", size="24sp", color="?attr/text_primary", ms="8dp", w="wrap_content", h="wrap_content"),
                    ],
                    w="match_parent", gravity="center_vertical",
                ),
                PROG(bar_id, bar_drawable, h="11dp", mt="12dp"),
                TV(id=sub_id, text="—", w="match_parent", h="wrap_content", mt="8dp", ellipsize="end", maxlines=1,
                   color="?attr/text_muted", size="10.5sp", font="jbmono_regular"),
            ],
            **attrs,
        )

    header = LL(
        [
            H(
                [
                    H([DOT("bg_dot_online", "7dp"), TV(text="ONLINE • LOCAL_NET", color="?attr/emerald_bright", size="10.5sp", font="jbmono_bold", ms="6dp", w="wrap_content", h="wrap_content", spacing="0.05")],
                      w="wrap_content", h="wrap_content", bg="@drawable/bg_chip_emerald", gravity="center_vertical", pads="10dp", padt="5dp", pade="10dp", padb="5dp"),
                    TV(text="TAC_NET // 01", color="?attr/text_muted", size="9.5sp", font="jbmono_bold", w="0dp", h="wrap_content", weight="1", gravity="end"),
                ],
                w="match_parent", gravity="center_vertical",
            ),
            H(
                [
                    LL(
                        [
                            TV(id="dashHostname", string="default_host", w="match_parent", h="wrap_content", ellipsize="end",
                               maxlines=1, color="?attr/text_primary", size="25sp", font="jbmono_bold", allcaps=True, ltr="true", tdir="ltr"),
                            TV(id="dashOs", text="—", w="match_parent", h="wrap_content", mt="2dp", ellipsize="end",
                               maxlines=1, color="?attr/text_secondary", size="11.5sp", font="jbmono_regular"),
                        ],
                        w="0dp", h="wrap_content", weight="1", mt="6dp",
                    ),
                    ART("reticle", "78dp", "78dp", ms="8dp"),
                ],
                w="match_parent", gravity="center_vertical",
            ),
        ],
        w="match_parent", h="wrap_content",
    )

    info = H(
        [
            ART("reticle", "58dp", "58dp", me="10dp"),
            LL(
                [
                    H([LABEL(string="lbl_console", size="11sp", color="?attr/primary", font="jbmono_bold", allcaps=False),
                        BATTERY_CHIP(ms="0dp", lg="end", w="wrap_content", size="9.5sp", pads="6dp", padt="2dp", pade="6dp", padb="2dp")],
                      w="match_parent", gravity="center_vertical"),
                    LABEL(string="lbl_node", size="9sp", color="?attr/text_muted", font="jbmono_bold", allcaps=False, mt="1dp"),
                    H(
                        [
                            mini_info_col("dash_uptime", "dashUptime", me="6dp", value_size="11sp", label_size="8.5sp"),
                            mini_info_col("dash_user", "dashUser", ms="6dp", me="6dp", value_size="11sp", label_size="8.5sp"),
                            mini_info_col("dash_battery", "dashBattery", ms="6dp", value_size="11sp", label_size="8.5sp"),
                        ],
                        w="match_parent", mt="10dp", baselineAligned=False,
                    ),
                ],
                w="0dp", h="wrap_content", weight="1",
            ),
        ],
        w="match_parent", h="wrap_content", mt="12dp", bg="@drawable/bg_card", pad="14dp", gravity="center_vertical",
    )

    cpu = stat("lbl_cpu_tactical", "ic_cpu", "bg_circle_green", "?attr/emerald_bright", "dashCpuModel", "dashCpu",
               "dashCpuBar", "dashCpuSub", TEMP_CHIP("Cpu", "bg_chip_emerald", "?attr/emerald_bright"), "progress_bar")
    gpu = stat("lbl_gpu_tactical", "ic_gpu", "bg_circle_sky", "?attr/cyan", "dashGpuName", "dashGpu",
               "dashGpuBar", "dashGpuSub", TEMP_CHIP("Gpu", "bg_chip_sky", "?attr/cyan"), "progress_cyan", card_id="dashGpuCard")
    gpu[1]["visibility"] = "gone"
    ram = LL(
        [
            H(
                [
                    IMG("ic_memory", w="36dp", h="36dp", bg="@drawable/bg_circle_amber_oval", tint="?attr/warning", pad="8dp"),
                    LL(
                        [
                            LABEL(string="lbl_ram_tactical", size="11sp", color="?attr/warning", font="jbmono_bold", allcaps=False),
                            LABEL(text="MEMORY BANK //", size="8.5sp", color="?attr/text_muted", font="jbmono_bold", allcaps=False, mt="1dp"),
                        ],
                        w="0dp", h="wrap_content", ms="10dp", weight="1",
                    ),
                    TV(id="dashRam", text="—", font="jbmono_bold", size="24sp", color="?attr/warning", ms="8dp", w="wrap_content", h="wrap_content"),
                ],
                w="match_parent", gravity="center_vertical",
            ),
            PROG("dashRamBar", "progress_amber", h="11dp", mt="12dp"),
            TV(id="dashRamSub", text="—", w="match_parent", h="wrap_content", mt="8dp", ellipsize="end", maxlines=1,
               color="?attr/text_muted", size="10.5sp", font="jbmono_regular"),
        ],
        w="match_parent", h="wrap_content", mt="12dp", bg="@drawable/bg_card_amber", pad="14dp",
    )

    btns = [
        POWER_BTN("btnShutdown", "bg_power_danger", "ic_power", "power_shutdown", "?attr/white", pad="12dp"),
        POWER_BTN("btnRestart", "bg_power_warning", "ic_restart", "power_restart", "?attr/on_accent", pad="12dp"),
        POWER_BTN("btnLock", "bg_power_sky", "ic_lock", "power_lock", "?attr/on_accent", pad="12dp"),
        POWER_BTN("btnCancelShutdown", "bg_power_neutral", "ic_cancel", "power_cancel", "?attr/text_primary", pad="12dp"),
    ]
    power = [
        TV(string="dash_power_title", w="wrap_content", h="wrap_content", mt="18dp", color="?attr/primary", size="12sp", font="jbmono_bold", allcaps=True, spacing="0.05"),
        TV(string="dash_power_hint", w="match_parent", h="wrap_content", mt="2dp", color="?attr/text_muted", size="10.5sp", font="jbmono_regular"),
        *POWER_GRID(btns, gap="8dp", row_gap="10dp"),
    ]
    power[2][1]["mt"] = "10dp"

    root = LL([header, info, cpu, gpu, ram, *power], w="match_parent", h="wrap_content",
              pads="14dp", padt="12dp", pade="14dp", padb="26dp")
    return SCROLL(root)


# ============================================================ 7. Windows 95

def dash_win95():
    def title_btn(sym):
        return TV(text=sym, color="?attr/text_primary", size="9sp", font="jbmono_bold", w="18dp", h="15dp",
                  bg="@drawable/bg_button_surface", gravity="center", ms="2dp", ltr="true")

    title_bar = H(
        [
            TV(text="PC Remote - ", color="?attr/on_accent", size="12sp", font="cairo_bold", w="wrap_content", h="wrap_content"),
            TV(id="dashHostname", string="default_host", w="0dp", h="wrap_content", weight="1", ellipsize="end", maxlines=1,
               color="?attr/on_accent", size="12sp", font="jbmono_bold", allcaps=True, ltr="true", tdir="ltr"),
            title_btn("_"), title_btn("□"), title_btn("×"),
        ],
        w="match_parent", bg="?attr/primary", gravity="center_vertical", pad="5dp", pads="6dp", pade="5dp",
    )

    toolbar = H(
        [
            H([DOT("bg_dot_online", "7dp"), TV(string="status_online", color="?attr/text_primary", size="11sp", font="cairo_bold", ms="5dp", w="wrap_content", h="wrap_content")],
              w="wrap_content", h="wrap_content", bg="@drawable/bg_button_surface", gravity="center_vertical", pads="8dp", padt="4dp", pade="8dp", padb="4dp"),
            ART("w95_logo", "24dp", "22dp", ms="8dp"),
            TV(id="dashOs", text="—", w="0dp", h="wrap_content", weight="1", ms="6dp", ellipsize="end", maxlines=1,
               color="?attr/text_primary", size="11.5sp", font="cairo_bold"),
            BATTERY_CHIP(ms="6dp", bg="@drawable/bg_chip_emerald", color="?attr/emerald_bright", size="10.5sp"),
        ],
        w="match_parent", gravity="center_vertical", pad="6dp", mt="1dp",
    )

    menubar = H(
        [
            TV(text="File", color="?attr/text_primary", size="11sp", w="wrap_content", h="wrap_content", me="14dp"),
            TV(text="Edit", color="?attr/text_primary", size="11sp", w="wrap_content", h="wrap_content", me="14dp"),
            TV(text="View", color="?attr/text_primary", size="11sp", w="wrap_content", h="wrap_content", me="14dp"),
            TV(text="Tools", color="?attr/text_primary", size="11sp", w="wrap_content", h="wrap_content", me="14dp"),
            TV(text="Help", color="?attr/text_primary", size="11sp", w="wrap_content", h="wrap_content"),
        ],
        w="match_parent", pad="6dp", pads="10dp", pade="10dp", padt="5dp", padb="5dp",
    )

    def field(label_string, value_id):
        return H(
            [
                IMG("ic_clock" if value_id == "dashUptime" else ("ic_user" if value_id == "dashUser" else "ic_link"),
                    w="15dp", h="15dp", tint="?attr/text_primary"),
                TV(string=label_string, color="?attr/text_primary", size="10.5sp", font="cairo_bold", ms="5dp", w="wrap_content", h="wrap_content"),
                VALUE(value_id, size="11sp", color="?attr/text_primary", font="cairo_bold", ms="6dp", w="0dp", weight="1"),
            ],
            w="0dp", h="wrap_content", weight="1", me="10dp", gravity="center_vertical",
        )

    info = LL(
        [
            TV(text="System Information", color="?attr/text_primary", size="11.5sp", font="cairo_bold", w="wrap_content", h="wrap_content", bg="?attr/bg", pads="4dp", pade="4dp"),
            H([field("dash_uptime", "dashUptime"), field("dash_user", "dashUser"), field("dash_battery", "dashBattery")],
              w="match_parent", mt="6dp", gravity="center_vertical", baselineAligned=False),
        ],
        w="match_parent", h="wrap_content", bg="@drawable/bg_card", pad="12dp", padt="8dp",
    )

    def group(title_string, value_id, bar_id, sub_id, bar_drawable, temp=None, card_id=None, card_bg="bg_card", model_id=None):
        title_kids = [TV(string=title_string, color="?attr/text_primary", size="11.5sp", font="cairo_bold", w="wrap_content", h="wrap_content", bg="?attr/bg", pads="4dp", pade="4dp")]
        if temp is not None:
            title_kids.append(temp)
        head = H(title_kids, w="match_parent", gravity="center_vertical")
        rows = [head]
        if model_id:
            rows.append(TV(id=model_id, text="—", w="match_parent", h="wrap_content", mt="4dp", ellipsize="end", maxlines=1,
                           color="?attr/text_secondary", size="11.5sp", font="cairo_regular"))
        rows += [
            H(
                [
                    TV(id=value_id, text="—", font="jbmono_bold", size="23sp", color="?attr/text_primary", w="wrap_content", h="wrap_content"),
                    PROG(bar_id, bar_drawable, h="18dp", mt="0dp", w="0dp", weight="1", ms="10dp"),
                ],
                w="match_parent", mt="8dp", gravity="center_vertical",
            ),
            TV(id=sub_id, text="—", w="match_parent", h="wrap_content", mt="8dp", ellipsize="end", maxlines=1,
               color="?attr/text_muted", size="11sp"),
        ]
        attrs = dict(w="match_parent", h="wrap_content", mt="8dp", bg=f"@drawable/{card_bg}", pad="12dp", padt="8dp")
        if card_id:
            attrs["id"] = card_id
        return LL(rows, **attrs)

    cpu = group("lbl_cpu_win95", "dashCpu", "dashCpuBar", "dashCpuSub", "progress_emerald",
                TEMP_CHIP("Cpu", "bg_chip_emerald", "?attr/emerald_bright"), model_id="dashCpuModel")
    gpu = group("lbl_gpu_win95", "dashGpu", "dashGpuBar", "dashGpuSub", "progress_emerald",
                TEMP_CHIP("Gpu", "bg_chip_sky", "?attr/cyan"), card_id="dashGpuCard", model_id="dashGpuName")
    gpu[1]["visibility"] = "gone"
    ram = group("lbl_ram_win95", "dashRam", "dashRamBar", "dashRamSub", "progress_cyan", card_bg="bg_card")

    btns = [
        POWER_BTN("btnShutdown", "bg_power_danger", "ic_power", "power_shutdown", "?attr/text_primary", font="cairo_bold", size="11.5sp", allcaps=False, pad="11dp"),
        POWER_BTN("btnRestart", "bg_power_warning", "ic_restart", "power_restart", "?attr/text_primary", font="cairo_bold", size="11.5sp", allcaps=False, pad="11dp"),
        POWER_BTN("btnLock", "bg_power_sky", "ic_lock", "power_lock", "?attr/text_primary", font="cairo_bold", size="11.5sp", allcaps=False, pad="11dp"),
        POWER_BTN("btnCancelShutdown", "bg_power_neutral", "ic_cancel", "power_cancel", "?attr/text_primary", font="cairo_bold", size="11.5sp", allcaps=False, pad="11dp"),
    ]
    grid = POWER_GRID(btns, gap="6dp", row_gap="7dp")
    grid[0][1]["mt"] = "10dp"

    root = LL(
        [
            title_bar, toolbar, menubar,
            LL([info, cpu, gpu, ram, *grid], w="match_parent", h="wrap_content", pad="8dp", padb="16dp"),
        ],
        w="match_parent", h="wrap_content", bg="@drawable/bg_sheet", pad="3dp", mb="16dp",
    )
    outer = LL([root], w="match_parent", h="wrap_content", pad="8dp", padt="8dp", padb="20dp")
    return SCROLL(outer)


# =============================================================== 8. Cockpit

def dash_cockpit():
    def stat(label, icon, tile_bg, tint, model_id, value_id, bar_id, sub_id, temp, ring_drawable, card_id=None, card_bg="bg_card", accent="?attr/primary"):
        attrs = dict(w="match_parent", h="wrap_content", mt="12dp", bg=f"@drawable/{card_bg}", pad="14dp")
        if card_id:
            attrs["id"] = card_id
        return LL(
            [
                H(
                    [
                        RING(bar_id, ring_drawable, "92dp"),
                        LL(
                            [
                                H([IMG(icon, w="16dp", h="16dp", tint=tint), LABEL(string=label, size="11sp", color=accent, font="jbmono_bold", allcaps=False, ms="5dp"), temp],
                                  w="match_parent", gravity="center_vertical"),
                                *([TV(id=model_id, text="—", w="match_parent", h="wrap_content", mt="3dp", ellipsize="end",
                                      maxlines=1, color="?attr/text_secondary", size="11.5sp", font="cairo_regular")]
                                  if model_id else []),
                                # hidden big % for binding parity; the ring prints the value
                                TV(id=value_id, text="—", font="jbmono_bold", size="1sp", color="?attr/text_primary", visibility="gone", w="wrap_content", h="wrap_content"),
                                TV(id=sub_id, text="—", w="match_parent", h="wrap_content", mt="5dp", ellipsize="end", maxlines=1,
                                   color="?attr/text_muted", size="10.5sp", font="jbmono_regular"),
                            ],
                            w="0dp", h="wrap_content", ms="12dp", weight="1",
                        ),
                    ],
                    w="match_parent", gravity="center_vertical",
                ),
            ],
            **attrs,
        )

    header = LL(
        [
            H(
                [
                    DOT("bg_dot_online", "7dp"),
                    TV(text="TELEMETRY CONNECTED", color="?attr/primary", size="10.5sp", font="jbmono_bold", ms="6dp", w="wrap_content", h="wrap_content", spacing="0.07"),
                    TV(text=" • ", color="?attr/text_muted", size="10.5sp", font="jbmono_bold", w="wrap_content", h="wrap_content"),
                    TV(text="NODE_01", color="?attr/text_secondary", size="10.5sp", font="jbmono_bold", w="0dp", h="wrap_content", weight="1"),
                    ART("w95_logo", "22dp", "20dp"),
                ],
                w="match_parent", gravity="center_vertical",
            ),
            TV(id="dashHostname", string="default_host", w="match_parent", h="wrap_content", mt="5dp", ellipsize="end", maxlines=1,
               color="?attr/text_primary", size="20sp", font="jbmono_bold", allcaps=True, ltr="true", tdir="ltr"),
            TV(id="dashOs", text="—", w="match_parent", h="wrap_content", mt="1dp", ellipsize="end", maxlines=1,
               color="?attr/text_secondary", size="11.5sp"),
        ],
        w="match_parent", h="wrap_content",
    )

    bezel = H(
        [
            mini_info_col("dash_uptime", "dashUptime", me="6dp", value_size="10.5sp", label_size="8sp"),
            mini_info_col("dash_user", "dashUser", ms="6dp", me="6dp", value_size="10.5sp", label_size="8sp"),
            mini_info_col("dash_battery", "dashBattery", ms="6dp", value_size="10.5sp", label_size="8sp"),
            BATTERY_CHIP(ms="4dp", size="9.5sp", pads="6dp", padt="2dp", pade="6dp", padb="2dp"),
        ],
        w="match_parent", h="wrap_content", mt="12dp", bg="@drawable/bg_card_soft", pad="11dp", gravity="center_vertical", baselineAligned=False,
    )

    cpu = stat("lbl_cpu_cockpit", "ic_cpu", "bg_card", "?attr/primary", "dashCpuModel", "dashCpu", "dashCpuBar", "dashCpuSub",
               TEMP_CHIP("Cpu", "bg_chip_emerald", "?attr/emerald_bright"), "progress_ring_cyan")
    gpu = stat("lbl_gpu_cockpit", "ic_gpu", "bg_card", "?attr/cyan", "dashGpuName", "dashGpu", "dashGpuBar", "dashGpuSub",
               TEMP_CHIP("Gpu", "bg_chip_sky", "?attr/cyan"), "progress_ring_cyan", card_id="dashGpuCard")
    gpu[1]["visibility"] = "gone"
    ram = stat("lbl_ram_cockpit", "ic_memory", "bg_card", "?attr/warning", None, "dashRam", "dashRamBar", "dashRamSub",
               None, "progress_ring_amber", card_bg="bg_card_amber", accent="?attr/warning")
    ram[2][:] = [c for c in ram[2] if not (c[0] == "TextView" and c[1].get("id") is None and c[1].get("text") == "—")]

    btns = [
        POWER_BTN("btnShutdown", "bg_power_danger", "ic_power", "power_shutdown", "?attr/white", pad="12dp"),
        POWER_BTN("btnRestart", "bg_power_warning", "ic_restart", "power_restart", "?attr/on_accent", pad="12dp"),
        POWER_BTN("btnLock", "bg_power_sky", "ic_lock", "power_lock", "?attr/on_accent", pad="12dp"),
        POWER_BTN("btnCancelShutdown", "bg_power_neutral", "ic_cancel", "power_cancel", "?attr/text_primary", pad="12dp"),
    ]
    power = [
        TV(string="dash_power_title", w="wrap_content", h="wrap_content", mt="18dp", color="?attr/primary", size="12sp", font="jbmono_bold", allcaps=True, spacing="0.05"),
        TV(string="dash_power_hint", w="match_parent", h="wrap_content", mt="2dp", color="?attr/text_muted", size="10.5sp", font="jbmono_regular"),
        *POWER_GRID(btns, gap="8dp", row_gap="10dp"),
    ]
    power[2][1]["mt"] = "10dp"

    root = LL([header, bezel, cpu, gpu, ram, *power], w="match_parent", h="wrap_content",
              pads="14dp", padt="12dp", pade="14dp", padb="26dp")
    return SCROLL(root)


# ============================================================= 9. Synthwave

def dash_synthwave():
    def stat(label, icon, tile_bg, tint, model_id, value_id, bar_id, eq_id, sub_id, temp, bar_drawable, card_id=None, bar_tone="progress_cyan", accent="?attr/primary"):
        attrs = dict(w="match_parent", h="wrap_content", mt="12dp", bg="@drawable/bg_card", pad="14dp")
        if card_id:
            attrs["id"] = card_id
        left = LL(
            [
                H([LABEL(string=label, size="11.5sp", color=accent, font="jbmono_bold", allcaps=False), temp],
                  w="match_parent", gravity="center_vertical"),
                TV(id=model_id, text="—", w="match_parent", h="wrap_content", mt="2dp", ellipsize="end", maxlines=1,
                   color="?attr/text_secondary", size="11.5sp", font="cairo_regular"),
                TV(id=value_id, text="—", font="jbmono_bold", size="27sp", color="?attr/text_primary",
                   shadowColor=accent, shadowRadius="10", shadowDx="0", shadowDy="0",
                   mt="1dp", w="wrap_content", h="wrap_content"),
                TV(id=sub_id, text="—", w="match_parent", h="wrap_content", mt="3dp", ellipsize="end", maxlines=1,
                   color="?attr/text_muted", size="10.5sp", font="jbmono_regular"),
            ],
            w="0dp", h="wrap_content", weight="1",
        )
        right = H([EQ(eq_id, "progress_equalizer", "98dp", "86dp")], w="wrap_content", h="wrap_content", ms="8dp")
        return LL(
            [
                H(
                    [
                        IMG(icon, w="34dp", h="34dp", bg=f"@drawable/{tile_bg}", tint=tint, pad="8dp", me="9dp"),
                        left,
                        right,
                    ],
                    w="match_parent", gravity="top",
                ),
                PROG(bar_id, bar_drawable, h="13dp", mt="10dp"),
            ],
            **attrs,
        )

    header = H(
        [
            LL(
                [
                    H([DOT("bg_dot_online", "8dp"), TV(text="ONLINE", color="?attr/emerald_bright", size="11.5sp", font="jbmono_bold", ms="6dp", w="wrap_content", h="wrap_content", spacing="0.1"),
                        TV(text=" •  NODE_01", color="?attr/text_muted", size="10sp", font="jbmono_bold", w="wrap_content", h="wrap_content")],
                      w="match_parent", gravity="center_vertical"),
                    TV(id="dashHostname", string="default_host", w="match_parent", h="wrap_content", mt="5dp", ellipsize="end", maxlines=1,
                       color="?attr/text_primary", size="23sp", font="jbmono_bold", allcaps=True, ltr="true", tdir="ltr",
                       shadowColor="?attr/primary", shadowRadius="12", shadowDx="0", shadowDy="0"),
                    TV(id="dashOs", text="—", w="match_parent", h="wrap_content", mt="2dp", ellipsize="end", maxlines=1,
                       color="?attr/text_secondary", size="11.5sp"),
                ],
                w="0dp", h="wrap_content", weight="1",
            ),
            ART("palm_sun", "128dp", "92dp", ms="6dp"),
        ],
        w="match_parent", gravity="center_vertical",
    )

    info = LL(
        [
            H(
                [
                    mini_info_col("dash_uptime", "dashUptime", me="6dp", value_size="11.5sp"),
                    mini_info_col("dash_user", "dashUser", ms="6dp", me="6dp", value_size="11.5sp"),
                    mini_info_col("dash_battery", "dashBattery", ms="6dp", value_size="11.5sp"),
                    BATTERY_CHIP(ms="4dp", size="9.5sp", pads="6dp", padt="2dp", pade="6dp", padb="2dp"),
                ],
                w="match_parent", baselineAligned=False, gravity="center_vertical",
            ),
        ],
        w="match_parent", h="wrap_content", mt="12dp", bg="@drawable/bg_card", pad="14dp",
    )

    cpu = stat("lbl_cpu_synthwave", "ic_cpu", "bg_circle_green", "?attr/emerald_bright", "dashCpuModel", "dashCpu",
               "dashCpuBar", "dashCpuEq", "dashCpuSub", TEMP_CHIP("Cpu", "bg_chip_emerald", "?attr/emerald_bright"), "progress_cyan")
    gpu = stat("lbl_gpu_synthwave", "ic_gpu", "bg_circle_sky", "?attr/cyan", "dashGpuName", "dashGpu",
               "dashGpuBar", "dashGpuEq", "dashGpuSub", TEMP_CHIP("Gpu", "bg_chip_sky", "?attr/cyan"), "progress_cyan", card_id="dashGpuCard")
    gpu[1]["visibility"] = "gone"

    ram = LL(
        [
            H(
                [
                    IMG("ic_memory", w="34dp", h="34dp", bg="@drawable/bg_circle_amber_oval", tint="?attr/warning", pad="8dp", me="9dp"),
                    LL(
                        [
                            H([LABEL(string="lbl_ram_synthwave", size="11.5sp", color="?attr/warning", font="jbmono_bold", allcaps=False)],
                              w="match_parent", gravity="center_vertical"),
                            TV(id="dashRam", text="—", font="jbmono_bold", size="27sp", color="?attr/text_primary",
                               shadowColor="?attr/warning", shadowRadius="10", shadowDx="0", shadowDy="0", w="wrap_content", h="wrap_content"),
                        ],
                        w="0dp", h="wrap_content", weight="1",
                    ),
                ],
                w="match_parent", gravity="center_vertical",
            ),
            PROG("dashRamBar", "progress_amber", h="13dp", mt="10dp"),
            TV(id="dashRamSub", text="—", w="match_parent", h="wrap_content", mt="8dp", ellipsize="end", maxlines=1,
               color="?attr/text_muted", size="10.5sp", font="jbmono_regular"),
        ],
        w="match_parent", h="wrap_content", mt="12dp", bg="@drawable/bg_card_amber", pad="14dp",
    )

    btns = [
        POWER_BTN("btnShutdown", "bg_power_danger", "ic_power", "power_shutdown", "?attr/white", pad="12dp"),
        POWER_BTN("btnRestart", "bg_power_warning", "ic_restart", "power_restart", "?attr/on_accent", pad="12dp"),
        POWER_BTN("btnLock", "bg_power_sky", "ic_lock", "power_lock", "?attr/on_accent", pad="12dp"),
        POWER_BTN("btnCancelShutdown", "bg_power_neutral", "ic_cancel", "power_cancel", "?attr/text_primary", pad="12dp"),
    ]
    power = [
        TV(string="dash_power_title", w="wrap_content", h="wrap_content", mt="18dp", color="?attr/primary", size="12sp", font="jbmono_bold", allcaps=True, spacing="0.05"),
        TV(string="dash_power_hint", w="match_parent", h="wrap_content", mt="2dp", color="?attr/text_muted", size="10.5sp", font="jbmono_regular"),
        *POWER_GRID(btns, gap="8dp", row_gap="10dp"),
    ]
    power[2][1]["mt"] = "10dp"

    root = LL([header, info, cpu, gpu, ram, *power], w="match_parent", h="wrap_content",
              pads="14dp", padt="12dp", pade="14dp", padb="26dp")
    return SCROLL(root)


# ============================================================ 10. Cyberpunk

def dash_cyber():
    def stat(label, model_id, value_id, bar_id, eq_id, sub_id, temp, bar_drawable, card_id=None, card_bg="bg_card", accent="?attr/primary"):
        attrs = dict(w="match_parent", h="wrap_content", mt="12dp", bg=f"@drawable/{card_bg}", pad="14dp")
        if card_id:
            attrs["id"] = card_id
        eq = EQ(eq_id, "progress_equalizer_cyan", "96dp", "48dp", me="0dp") if eq_id else None
        top_right = eq if eq is not None else TV(text="", w="1dp", h="1dp", visibility="gone")
        return LL(
            [
                H(
                    [
                        LL(
                            [
                                H([LABEL(string=label, size="11.5sp", color=accent, font="jbmono_bold", allcaps=False), temp],
                                  w="match_parent", gravity="center_vertical"),
                                *([TV(id=model_id, text="—", w="match_parent", h="wrap_content", mt="3dp", ellipsize="end", maxlines=1,
                                      color="?attr/text_secondary", size="11.5sp", font="cairo_regular")]
                                  if model_id else []),
                                TV(id=value_id, text="—", font="jbmono_bold", size="28sp", color=accent, mt="1dp", w="wrap_content", h="wrap_content"),
                            ],
                            w="0dp", h="wrap_content", weight="1",
                        ),
                        top_right,
                    ],
                    w="match_parent", gravity="top",
                ),
                PROG(bar_id, bar_drawable, h="12dp", mt="10dp"),
                TV(id=sub_id, text="—", w="match_parent", h="wrap_content", mt="8dp", ellipsize="end", maxlines=1,
                   color="?attr/text_muted", size="10.5sp", font="jbmono_regular"),
            ],
            **attrs,
        )

    banner = H(
        [
            DOT("bg_dot_online", "7dp"),
            TV(text=" NET_LINK: ONLINE", color="?attr/on_accent", size="11.5sp", font="jbmono_bold", w="wrap_content", h="wrap_content", spacing="0.05"),
            TV(text=" // SYS_OK", color="?attr/on_accent", size="10.5sp", font="jbmono_bold", w="0dp", h="wrap_content", weight="1"),
        ],
        w="match_parent", h="wrap_content", bg="@drawable/bg_pill", gravity="center_vertical", pads="12dp", padt="7dp", pade="12dp", padb="7dp",
    )

    header = LL(
        [
            banner,
            TV(id="dashHostname", string="default_host", w="match_parent", h="wrap_content", mt="9dp", ellipsize="end", maxlines=1,
               color="?attr/primary", size="27sp", font="jbmono_bold", allcaps=True, ltr="true", tdir="ltr",
               shadowColor="?attr/primary", shadowRadius="8", shadowDx="2", shadowDy="0"),
            H(
                [
                    TV(text="[HW_ID: ", color="?attr/text_muted", size="10.5sp", font="jbmono_bold", w="wrap_content", h="wrap_content"),
                    TV(id="dashOs", text="—", color="?attr/text_secondary", size="10.5sp", font="jbmono_bold", w="0dp", h="wrap_content", weight="1", ellipsize="end", maxlines=1),
                    TV(text="]", color="?attr/text_muted", size="10.5sp", font="jbmono_bold", w="wrap_content", h="wrap_content"),
                    BATTERY_CHIP(ms="8dp", size="9.5sp", pads="6dp", padt="2dp", pade="6dp", padb="2dp"),
                ],
                w="match_parent", mt="3dp", gravity="center_vertical",
            ),
        ],
        w="match_parent", h="wrap_content",
    )

    info = LL(
        [
            H(
                [
                    mini_info_col("dash_uptime", "dashUptime", me="6dp", value_size="11.5sp"),
                    mini_info_col("dash_user", "dashUser", ms="6dp", me="6dp", value_size="11.5sp"),
                    mini_info_col("dash_battery", "dashBattery", ms="6dp", value_size="11.5sp"),
                ],
                w="match_parent", baselineAligned=False,
            ),
        ],
        w="match_parent", h="wrap_content", mt="12dp", bg="@drawable/bg_card_soft", pad="13dp",
    )

    cpu = stat("lbl_cpu_cyber", "dashCpuModel", "dashCpu", "dashCpuBar", "dashCpuEq", "dashCpuSub",
               TEMP_CHIP("Cpu", "bg_chip_emerald", "?attr/emerald_bright"), "progress_bar")
    gpu = stat("lbl_gpu_cyber", "dashGpuName", "dashGpu", "dashGpuBar", "dashGpuEq", "dashGpuSub",
               TEMP_CHIP("Gpu", "bg_chip_sky", "?attr/cyan"), "progress_cyan", card_id="dashGpuCard", accent="?attr/cyan")
    gpu[1]["visibility"] = "gone"
    ram = stat("lbl_ram_cyber", None, "dashRam", "dashRamBar", None, "dashRamSub", None, "progress_amber",
               card_bg="bg_card_amber", accent="?attr/warning")

    btns = [
        POWER_BTN("btnShutdown", "bg_power_danger", "ic_power", "power_shutdown", "?attr/white", pad="12dp"),
        POWER_BTN("btnRestart", "bg_power_warning", "ic_restart", "power_restart", "?attr/on_accent", pad="12dp"),
        POWER_BTN("btnLock", "bg_power_sky", "ic_lock", "power_lock", "?attr/cyan", pad="12dp"),
        POWER_BTN("btnCancelShutdown", "bg_power_neutral", "ic_cancel", "power_cancel", "?attr/danger", pad="12dp"),
    ]
    power = [
        TV(string="dash_power_title", w="wrap_content", h="wrap_content", mt="18dp", color="?attr/primary", size="12sp", font="jbmono_bold", allcaps=True, spacing="0.05"),
        TV(string="dash_power_hint", w="match_parent", h="wrap_content", mt="2dp", color="?attr/text_muted", size="10.5sp", font="jbmono_regular"),
        *POWER_GRID(btns, gap="8dp", row_gap="10dp"),
    ]
    power[2][1]["mt"] = "10dp"

    root = LL([header, info, cpu, gpu, ram, *power], w="match_parent", h="wrap_content",
              pads="13dp", padt="12dp", pade="13dp", padb="26dp")
    return SCROLL(root)


BUILDERS = {
    "obsidian": dash_obsidian,
    "matrix": dash_matrix,
    "glass": dash_glass,
    "dos": dash_dos,
    "pixel": dash_pixel,
    "tactical": dash_tactical,
    "win95": dash_win95,
    "cockpit": dash_cockpit,
    "synthwave": dash_synthwave,
    "cyber": dash_cyber,
}


def build_dashboards(res_layout: Path, themes) -> int:
    res_layout.mkdir(parents=True, exist_ok=True)
    written = 0
    for theme in themes:
        tid = theme["id"]
        builder = BUILDERS.get(tid)
        if builder is None:
            continue
        node = builder()
        xml = '<?xml version="1.0" encoding="utf-8"?>\n' + _render(node) + "\n"
        (res_layout / f"view_dashboard_{tid}.xml").write_text(xml, encoding="utf-8", newline="\n")
        written += 1
    return written
