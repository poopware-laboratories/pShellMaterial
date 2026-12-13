/* Renders common GTK 3 widgets with the installed theme to a PNG.
   cc gtk3_sheet.c $(pkg-config --cflags --libs gtk+-3.0) && ./a.out THEME out.png */
#include <gtk/gtk.h>
static int errors;
static void on_error(GtkCssProvider *p, GtkCssSection *s, GError *e, gpointer d) {
    g_printerr("css line %u: %s\n", gtk_css_section_get_start_line(s) + 1, e->message); errors++;
}
static void add(GtkWidget *box, GtkWidget *w) { gtk_box_pack_start(GTK_BOX(box), w, FALSE, FALSE, 0); }
static GtkWidget *button(const char *t, const char *cls) {
    GtkWidget *b = gtk_button_new_with_label(t);
    if (cls) gtk_style_context_add_class(gtk_widget_get_style_context(b), cls);
    return b;
}
int main(int c, char **v) {
    gtk_init(&c, &v);
    g_object_set(gtk_settings_get_default(), "gtk-theme-name", v[1], NULL);
    GtkCssProvider *p = gtk_css_provider_new();      /* parse again only to report errors */
    g_signal_connect(p, "parsing-error", G_CALLBACK(on_error), NULL);
    char *path = g_build_filename(g_get_user_data_dir(), "themes", v[1], "gtk-3.0", "gtk.css", NULL);
    gtk_css_provider_load_from_path(p, path, NULL);

    GtkWidget *win = gtk_offscreen_window_new(), *all = gtk_box_new(GTK_ORIENTATION_VERTICAL, 0);
    GtkWidget *hb = gtk_header_bar_new(), *box = gtk_box_new(GTK_ORIENTATION_VERTICAL, 14), *row;
    gtk_header_bar_set_title(GTK_HEADER_BAR(hb), "GTK 3 app");
    gtk_header_bar_pack_start(GTK_HEADER_BAR(hb), button("Open", NULL));
    gtk_header_bar_pack_end(GTK_HEADER_BAR(hb), button("Save", "suggested-action"));
    add(all, hb);
    g_object_set(box, "margin", 18, NULL);
    add(all, box);
    row = gtk_box_new(GTK_ORIENTATION_HORIZONTAL, 8);
    add(row, button("Normal", NULL)); add(row, button("Delete", "destructive-action")); add(row, button("Flat", "flat"));
    GtkWidget *off = button("Disabled", NULL); gtk_widget_set_sensitive(off, FALSE); add(row, off); add(box, row);
    GtkWidget *e = gtk_entry_new(); gtk_entry_set_text(GTK_ENTRY(e), "Text entry"); add(box, e);
    add(box, gtk_spin_button_new_with_range(0, 100, 1));
    row = gtk_box_new(GTK_ORIENTATION_HORIZONTAL, 14);
    GtkWidget *s1 = gtk_switch_new(), *s2 = gtk_switch_new(), *k = gtk_check_button_new_with_label("Check"), *r = gtk_radio_button_new_with_label(NULL, "Radio");
    gtk_switch_set_active(GTK_SWITCH(s1), TRUE); gtk_toggle_button_set_active(GTK_TOGGLE_BUTTON(k), TRUE);
    add(row, s1); add(row, s2); add(row, k); add(row, r); add(box, row);
    GtkWidget *sc = gtk_scale_new_with_range(GTK_ORIENTATION_HORIZONTAL, 0, 100, 1); gtk_range_set_value(GTK_RANGE(sc), 60);
    gtk_scale_set_draw_value(GTK_SCALE(sc), FALSE); add(box, sc);
    GtkWidget *pb = gtk_progress_bar_new(); gtk_progress_bar_set_fraction(GTK_PROGRESS_BAR(pb), .4); add(box, pb);
    GtkWidget *l = gtk_list_box_new();
    for (int i = 0; i < 3; i++) { GtkWidget *t = gtk_label_new((const char *[]){"First row", "Selected row", "Third row"}[i]); g_object_set(t, "margin", 10, "xalign", 0.0, NULL); gtk_list_box_insert(GTK_LIST_BOX(l), t, -1); }
    gtk_list_box_select_row(GTK_LIST_BOX(l), gtk_list_box_get_row_at_index(GTK_LIST_BOX(l), 1)); add(box, l);
    GtkWidget *nb = gtk_notebook_new();
    for (int i = 0; i < 2; i++) gtk_notebook_append_page(GTK_NOTEBOOK(nb), gtk_label_new("Page content"), gtk_label_new(i ? "Second" : "First"));
    add(box, nb);
    gtk_container_add(GTK_CONTAINER(win), all);
    gtk_widget_set_size_request(win, 412, -1);
    gtk_widget_show_all(win);
    for (gint64 end = g_get_monotonic_time() + 600000; g_get_monotonic_time() < end;) gtk_main_iteration_do(FALSE);
    gdk_pixbuf_save(gtk_offscreen_window_get_pixbuf(GTK_OFFSCREEN_WINDOW(win)), v[2], "png", NULL, NULL);
    return errors != 0;
}
