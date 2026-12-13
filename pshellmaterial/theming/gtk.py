"""GTK 3 and GTK 4 / libadwaita stylesheets from a Material 3 scheme."""


def _names(s):
    n = {}
    for k, (bg, fg) in {
        "window": ("surface", "onSurface"), "view": ("surface", "onSurface"),
        "headerbar": ("surface", "onSurface"), "sidebar": ("surfaceContainerLow", "onSurface"),
        "secondary_sidebar": ("surfaceContainerLow", "onSurface"),
        "card": ("surfaceContainerHigh", "onSurface"), "dialog": ("surfaceContainerHigh", "onSurface"),
        "popover": ("surfaceContainer", "onSurface"), "thumbnail": ("surfaceContainerHigh", "onSurface"),
        "accent": ("primary", "onPrimary"), "destructive": ("error", "onError"),
        "error": ("error", "onError"), "success": ("tertiary", "onTertiary"),
        "warning": ("tertiary", "onTertiary"),
    }.items():
        n[k + "_bg_color"], n[k + "_fg_color"] = s[bg], s[fg]
    for k, r in {"accent": "primary", "destructive": "error", "error": "error",
                 "success": "tertiary", "warning": "tertiary"}.items():
        n[k + "_color"] = s[r]
    n["headerbar_backdrop_color"] = s["surface"]
    n["sidebar_backdrop_color"] = s["surfaceContainerLow"]
    n["headerbar_border_color"] = s["outlineVariant"]
    # Names used by GTK 3's Adwaita and by many apps' own CSS.
    n.update({
        "theme_bg_color": s["surface"], "theme_fg_color": s["onSurface"],
        "theme_base_color": s["surface"], "theme_text_color": s["onSurface"],
        "theme_selected_bg_color": s["primary"], "theme_selected_fg_color": s["onPrimary"],
        "theme_unfocused_bg_color": s["surface"], "theme_unfocused_fg_color": s["onSurface"],
        "theme_unfocused_base_color": s["surface"], "theme_unfocused_text_color": s["onSurface"],
        "theme_unfocused_selected_bg_color": s["primary"],
        "theme_unfocused_selected_fg_color": s["onPrimary"],
        "borders": s["outlineVariant"], "unfocused_borders": s["outlineVariant"],
        "insensitive_bg_color": s["surfaceContainer"], "insensitive_fg_color": s["outline"],
        "insensitive_base_color": s["surfaceContainer"],
    })
    return n


def defines(s):
    roles = "".join(f"@define-color m3_{k} {v};\n" for k, v in s.items())
    return roles + "".join(f"@define-color {k} {v};\n" for k, v in _names(s).items())


GTK4 = """
/* Plain GTK 4 apps ignore libadwaita's colour names, so set the main parts directly. */
window.background { background-color: @m3_surface; color: @m3_onSurface; }
headerbar.titlebar { background: @m3_surface; color: @m3_onSurface; border: none; }
headerbar.titlebar:backdrop { background: @m3_surface; }
entry:focus-within, textview:focus-within { outline-color: alpha(@m3_primary, 0.6); }
button.suggested-action { background: @m3_primary; color: @m3_onPrimary; }
button.destructive-action { background: @m3_error; color: @m3_onError; }
/* Shape: Material 3 corners on top of libadwaita's own layout. */
button { border-radius: 9999px; }
button.card, .boxed-list, .card { border-radius: 20px; }
headerbar { box-shadow: none; }
entry, spinbutton { border-radius: 12px; }
popover > contents { border-radius: 16px; }
switch:checked > slider { background-color: @m3_onPrimary; }
switch:not(:checked) { background-color: @m3_surfaceContainerHighest; box-shadow: inset 0 0 0 2px @m3_outline; }
switch:not(:checked) > slider { background-color: @m3_outline; }
"""

GTK3 = """
* { text-shadow: none; -gtk-icon-shadow: none; outline-color: alpha(@m3_primary, 0.6); }
window, .background { background-color: @m3_surface; color: @m3_onSurface; }
decoration { border-radius: 16px 16px 0 0; }
label.dim-label, .dim-label { color: @m3_onSurfaceVariant; opacity: 1; }
*:disabled { color: alpha(@m3_onSurface, 0.38); }

headerbar, .titlebar, toolbar, .primary-toolbar, actionbar > revealer > box, searchbar > revealer > box {
  background: @m3_surface; color: @m3_onSurface; border: none; box-shadow: none; }
headerbar { min-height: 52px; padding: 0 8px; }
menubar { background: @m3_surface; color: @m3_onSurface; box-shadow: none; }

button { background: @m3_secondaryContainer; color: @m3_onSecondaryContainer; border: none;
  box-shadow: none; border-radius: 9999px; min-height: 32px; padding: 4px 16px;
  transition: background 150ms, border-radius 150ms; }
button:hover { background: mix(@m3_secondaryContainer, @m3_onSecondaryContainer, 0.08); }
button:active { background: mix(@m3_secondaryContainer, @m3_onSecondaryContainer, 0.14); border-radius: 12px; }
button:checked { background: @m3_primary; color: @m3_onPrimary; }
button:disabled { background: alpha(@m3_onSurface, 0.1); color: alpha(@m3_onSurface, 0.38); }
button.image-button { padding: 4px; min-width: 32px; }
button.flat, button.titlebutton, headerbar button.image-button, modelbutton.flat {
  background: transparent; color: @m3_onSurfaceVariant; }
button.flat:hover, button.titlebutton:hover, headerbar button.image-button:hover, modelbutton.flat:hover {
  background: alpha(@m3_onSurfaceVariant, 0.1); }
button.flat:checked { background: @m3_secondaryContainer; color: @m3_onSecondaryContainer; }
button.suggested-action { background: @m3_primary; color: @m3_onPrimary; }
button.suggested-action:hover { background: mix(@m3_primary, @m3_onPrimary, 0.1); }
button.destructive-action { background: @m3_error; color: @m3_onError; }
button.link { background: transparent; color: @m3_primary; }
.linked:not(.vertical) > button { border-radius: 0; }
.linked:not(.vertical) > button:first-child { border-radius: 9999px 0 0 9999px; }
.linked:not(.vertical) > button:last-child { border-radius: 0 9999px 9999px 0; }
.linked:not(.vertical) > button:only-child { border-radius: 9999px; }

entry, spinbutton:not(.vertical) { background: @m3_surfaceContainerHighest; color: @m3_onSurface; border: none;
  box-shadow: none; border-radius: 12px; min-height: 38px; padding: 0 12px; caret-color: @m3_primary; }
entry:focus, spinbutton:focus { box-shadow: inset 0 0 0 2px @m3_primary; }
entry image { color: @m3_onSurfaceVariant; }
entry:disabled, spinbutton:disabled { background: alpha(@m3_onSurface, 0.05); color: alpha(@m3_onSurface, 0.38); }
spinbutton:not(.vertical) entry, spinbutton:not(.vertical) entry:focus { background: none; box-shadow: none; }
spinbutton:not(.vertical) button { background: transparent; color: @m3_onSurfaceVariant; border-radius: 0; padding: 0 8px; }
textview text, iconview, .view { background-color: @m3_surface; color: @m3_onSurface; }
selection, *:selected { background-color: @m3_secondaryContainer; color: @m3_onSecondaryContainer; }

switch { background: @m3_surfaceContainerHighest; border: 2px solid @m3_outline; border-radius: 9999px;
  min-width: 48px; min-height: 24px; font-size: 0; }
switch slider { background: @m3_outline; border: none; box-shadow: none; border-radius: 9999px;
  min-width: 16px; min-height: 16px; margin: 4px; }
switch:checked { background: @m3_primary; border-color: @m3_primary; }
switch:checked > slider, switch:not(:checked) > slider { border: none; }
switch:checked slider { background: @m3_onPrimary; min-width: 20px; min-height: 20px; margin: 2px; }
switch:disabled { opacity: 0.4; }

check, radio { background: transparent; border: 2px solid @m3_onSurfaceVariant; box-shadow: none;
  min-width: 14px; min-height: 14px; color: transparent; }
check { border-radius: 4px; }
check:checked, check:indeterminate { background: @m3_primary; border-color: @m3_primary; color: @m3_onPrimary; }
radio:checked, radio:indeterminate { border-color: @m3_primary; color: @m3_primary; background: transparent; }
check:disabled, radio:disabled { opacity: 0.4; }

scale trough, progressbar trough { background: @m3_secondaryContainer; border: none; border-radius: 9999px; }
scale highlight, progressbar progress { background: @m3_primary; border: none; border-radius: 9999px; }
scale.horizontal trough { min-height: 12px; }
scale.vertical trough { min-width: 12px; }
scale slider { background: @m3_primary; border: none; box-shadow: none; border-radius: 9999px; }
scale.horizontal slider { min-width: 4px; min-height: 32px; margin: -12px 0; }
scale.vertical slider { min-width: 32px; min-height: 4px; margin: 0 -12px; }
scale:disabled { opacity: 0.4; }
progressbar.horizontal trough, progressbar.horizontal progress { min-height: 6px; }

notebook, notebook > stack, notebook > stack:not(:only-child) { background: @m3_surface; }
notebook > header { background: @m3_surface; border-color: @m3_outlineVariant; }
notebook > header tab { color: @m3_onSurfaceVariant; padding: 8px 16px; border: none; background: none; box-shadow: none; }
notebook > header.top > tabs > tab:checked { color: @m3_primary; box-shadow: inset 0 -3px @m3_primary; }

frame > border, scrolledwindow.frame { border-color: @m3_outlineVariant; border-radius: 12px; }
separator { background: @m3_outlineVariant; }
list { background: @m3_surface; color: @m3_onSurface; }
row { border-radius: 12px; }
row.activatable:hover { background: alpha(@m3_onSurface, 0.06); }
row:selected { background: @m3_secondaryContainer; color: @m3_onSecondaryContainer; }
treeview.view:selected { background-color: @m3_secondaryContainer; color: @m3_onSecondaryContainer; }
treeview.view header button { background: @m3_surface; color: @m3_onSurfaceVariant; border-radius: 0; }
.sidebar, stacksidebar list { background: @m3_surfaceContainerLow; }

menu, .menu, popover.background { background: @m3_surfaceContainer; color: @m3_onSurface;
  border: none; border-radius: 16px; padding: 6px; }
menuitem { border-radius: 10px; min-height: 28px; padding: 4px 10px; }
menuitem:hover { background: @m3_secondaryContainer; color: @m3_onSecondaryContainer; }
tooltip, tooltip.background { background: @m3_inverseSurface; border: none; border-radius: 8px; }
tooltip label { color: @m3_inverseOnSurface; }
infobar > revealer > box, infobar.info > revealer > box, infobar.question > revealer > box {
  background: @m3_secondaryContainer; color: @m3_onSecondaryContainer; border: none; }
infobar.warning > revealer > box { background: @m3_tertiaryContainer; color: @m3_onTertiaryContainer; }
infobar.error > revealer > box { background: @m3_errorContainer; color: @m3_onErrorContainer; }
infobar label { color: inherit; }
scrollbar, scrollbar trough { background: transparent; border: none; }
scrollbar slider { background: alpha(@m3_onSurfaceVariant, 0.5); border-radius: 9999px; min-width: 5px; min-height: 5px; }
"""


def gtk4_css(s):
    return defines(s) + GTK4


def gtk3_css(s, dark):
    base = "gtk-contained-dark.css" if dark else "gtk-contained.css"
    return f'@import url("resource:///org/gtk/libgtk/theme/Adwaita/{base}");\n' + defines(s) + GTK3
