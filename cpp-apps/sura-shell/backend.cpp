#include "backend.h"

#include <QDir>
#include <QFile>
#include <QTextStream>
#include <QStandardPaths>
#include <QProcess>
#include <QScreen>
#include <QGuiApplication>
#include <X11/Xlib.h>
#include <X11/Xatom.h>

#include <algorithm>

static QString resolveIconPath(const QString &icon) {
    if (icon.contains('/')) {
        if (QFile::exists(icon)) return icon;
        return icon;
    }
    QStringList sizes = {"scalable","128x128","96x96","64x64","48x48","32x32","24x24","22x22","16x16"};
    QStringList exts = {"svg","png","xpm"};
    // Directories under /usr/share/icons plus pixmaps
    QStringList roots;
    roots << "/usr/share/pixmaps";
    QDir iconsDir("/usr/share/icons");
    for (const QString &theme : iconsDir.entryList(QDir::Dirs | QDir::NoDotAndDotDot)) {
        roots << "/usr/share/icons/" + theme;
    }
    for (const QString &base : roots) {
        for (const QString &size : sizes) {
            for (const QString &ext : exts) {
                QString p = base + "/" + size + "/apps/" + icon + "." + ext;
                if (QFile::exists(p)) return p;
            }
        }
        // some themes store directly in apps/
        for (const QString &ext : exts) {
            QString p = base + "/apps/" + icon + "." + ext;
            if (QFile::exists(p)) return p;
        }
    }
    for (const QString &ext : exts) {
        QString p = "/usr/share/pixmaps/" + icon + "." + ext;
        if (QFile::exists(p)) return p;
    }
    return icon;
}

// ---------- DesktopIconModel ----------

DesktopIconModel::DesktopIconModel(QObject *parent) : QAbstractListModel(parent) {}

int DesktopIconModel::rowCount(const QModelIndex &parent) const {
    if (parent.isValid()) return 0;
    return m_icons.size();
}

QVariant DesktopIconModel::data(const QModelIndex &index, int role) const {
    if (!index.isValid() || index.row() >= m_icons.size()) return QVariant();
    const DesktopIcon &ic = m_icons[index.row()];
    switch (role) {
        case IdRole: return ic.id;
        case LabelRole: return ic.label;
        case IconRole: return ic.icon;
        case PathRole: return ic.path;
        case KindRole: return ic.kind;
    }
    return QVariant();
}

QHash<int,QByteArray> DesktopIconModel::roleNames() const {
    return {
        {IdRole, "iconId"},
        {LabelRole, "label"},
        {IconRole, "icon"},
        {PathRole, "path"},
        {KindRole, "kind"}
    };
}

void DesktopIconModel::setIcons(const QVector<DesktopIcon>& icons) {
    beginResetModel();
    m_icons = icons;
    endResetModel();
}

// ---------- AppModel ----------

AppModel::AppModel(QObject *parent) : QAbstractListModel(parent) {}

int AppModel::rowCount(const QModelIndex &parent) const {
    if (parent.isValid()) return 0;
    return m_apps.size();
}

QVariant AppModel::data(const QModelIndex &index, int role) const {
    if (!index.isValid() || index.row() >= m_apps.size()) return QVariant();
    const AppEntry &a = m_apps[index.row()];
    switch (role) {
        case NameRole:
            return (a.nameRu.isEmpty() ? a.nameEn : a.nameRu);
        case NameRuRole:
            return a.nameRu;
        case NameEnRole:
            return a.nameEn;
        case IconRole: return a.icon;
        case ExecRole: return a.exec;
        case CategoriesRole: return a.categories;
    }
    return QVariant();
}

QHash<int,QByteArray> AppModel::roleNames() const {
    return {
        {NameRole, "name"},
        {NameRuRole, "nameRu"},
        {NameEnRole, "nameEn"},
        {IconRole, "icon"},
        {ExecRole, "exec"},
        {CategoriesRole, "categories"}
    };
}

void AppModel::setApps(const QVector<AppEntry>& apps) {
    beginResetModel();
    m_apps = apps;
    endResetModel();
}

void AppModel::launch(int index) {
    if (index < 0 || index >= m_apps.size()) return;
    QProcess::startDetached("/bin/sh", {"-c", m_apps[index].exec});
}

// ---------- Backend ----------

Backend::Backend(QObject *parent) : QObject(parent) {
    m_desktopIcons = new DesktopIconModel(this);
    m_apps = new AppModel(this);
    refreshDesktop();
    refreshApps();
    refreshWindows();
}

void Backend::setLanguage(const QString &lang) {
    if (m_language == lang) return;
    m_language = lang;
    emit languageChanged();
}

QString Backend::text(const QString &key) const {
    // Minimal bilingual dictionary
    static const QHash<QString, QPair<QString,QString>> dict = {
        {"applications", {"Приложения", "Applications"}},
        {"search", {"Поиск", "Search"}},
        {"create_file", {"Создать текстовый файл", "Create text file"}},
        {"arrange", {"Выстроить по сетке", "Arrange in grid"}},
        {"refresh", {"Обновить", "Refresh"}},
        {"terminal", {"Открыть терминал", "Open terminal"}},
        {"wallpaper", {"Сменить обои", "Change wallpaper"}},
        {"open", {"Открыть", "Open"}},
        {"properties", {"Свойства", "Properties"}},
        {"rename", {"Переименовать", "Rename"}},
        {"delete", {"Удалить", "Delete"}},
    };
    auto it = dict.find(key);
    if (it == dict.end()) return key;
    return (m_language == "ru") ? it->first : it->second;
}

void Backend::launchCommand(const QString &cmd) {
    QProcess::startDetached("/bin/sh", {"-c", cmd});
}

QString Backend::resolveIcon(const QString &name) const {
    return resolveIconPath(name);
}

QString Backend::calculate(const QString &expr) const {
    // Very simple calculator: supports + - * / and parentheses via Qt? Use a tiny eval.
    // We'll try to evaluate using a safe approach: if expression contains only digits/operators/., use std::? 
    // Fallback: return expr.
    QString e = expr.trimmed();
    if (e.startsWith("=")) e = e.mid(1).trimmed();
    // basic check
    for (QChar c : e) {
        if (!(c.isDigit() || c == '+' || c == '-' || c == '*' || c == '/' || c == '.' || c == '(' || c == ')' || c == ' ')) {
            return QString();
        }
    }
    // Use a minimal recursive descent parser
    // (implementation below)
    struct Parser {
        const QString &s;
        int pos = 0;
        Parser(const QString &str) : s(str) {}
        double parseExpr() {
            double v = parseTerm();
            while (pos < s.size()) {
                if (s[pos] == '+') { pos++; v += parseTerm(); }
                else if (s[pos] == '-') { pos++; v -= parseTerm(); }
                else break;
            }
            return v;
        }
        double parseTerm() {
            double v = parseFactor();
            while (pos < s.size()) {
                if (s[pos] == '*') { pos++; v *= parseFactor(); }
                else if (s[pos] == '/') { pos++; double d = parseFactor(); v = (d != 0) ? v / d : 0; }
                else break;
            }
            return v;
        }
        double parseFactor() {
            while (pos < s.size() && s[pos] == ' ') pos++;
            if (pos >= s.size()) return 0;
            if (s[pos] == '(') {
                pos++;
                double v = parseExpr();
                if (pos < s.size() && s[pos] == ')') pos++;
                return v;
            }
            if (s[pos] == '-') { pos++; return -parseFactor(); }
            int start = pos;
            while (pos < s.size() && (s[pos].isDigit() || s[pos] == '.')) pos++;
            bool ok;
            double v = s.mid(start, pos-start).toDouble(&ok);
            if (!ok) v = 0;
            while (pos < s.size() && s[pos] == ' ') pos++;
            return v;
        }
    };
    Parser p(e);
    double res = p.parseExpr();
    return QString::number(res, 'g', 12);
}

void Backend::refreshDesktop() {
    loadDesktopIcons();
}

void Backend::refreshApps() {
    loadApps();
}

void Backend::refreshWindows() {
    loadWindows();
}

int Backend::appCount() const {
    return m_apps->rowCount();
}


void Backend::loadDesktopIcons() {
    QVector<DesktopIcon> icons;
    icons.push_back({"install", "Install VolgaOS", resolveIconPath("calamares"), "calamares", "app"});
    icons.push_back({"terminal", "VTerminal", resolveIconPath("vterminal"), "/usr/bin/vterminal", "app"});
    icons.push_back({"settings", "Settings", resolveIconPath("volga-settings"), "/usr/bin/volga-settings", "app"});
    icons.push_back({"firefox", "Firefox", resolveIconPath("firefox"), "/usr/bin/firefox", "app"});
    icons.push_back({"files", "Files", resolveIconPath("system-file-manager"), "/usr/bin/nautilus", "app"});
    icons.push_back({"trash", "Trash", resolveIconPath("user-trash"), "", "trash"});
    m_desktopIcons->setIcons(icons);
}

void Backend::loadApps() {
    QVector<AppEntry> apps;
    QStringList dirs = {"/usr/share/applications", QDir::homePath() + "/.local/share/applications"};
    for (const QString &dir : dirs) {
        QDir d(dir);
        for (const QString &file : d.entryList({"*.desktop"}, QDir::Files)) {
            QFile f(d.filePath(file));
            if (!f.open(QIODevice::ReadOnly | QIODevice::Text)) continue;
            QTextStream ts(&f);
            QString name, nameRu, nameEn, icon, exec, categories;
            bool inEntry = false;
            while (!ts.atEnd()) {
                QString line = ts.readLine().trimmed();
                if (line == "[Desktop Entry]") { inEntry = true; continue; }
                if (line.startsWith("[")) { inEntry = false; continue; }
                if (!inEntry) continue;
                if (line.startsWith("Name[ru]=")) nameRu = line.mid(9);
                else if (line.startsWith("Name=")) name = line.mid(5);
                else if (line.startsWith("Name[en]=")) nameEn = line.mid(9);
                else if (line.startsWith("Icon=")) icon = line.mid(5);
                else if (line.startsWith("Exec=")) exec = line.mid(5);
                else if (line.startsWith("Categories=")) categories = line.mid(11);
                else if (line.startsWith("NoDisplay=") && line.mid(10).toLower() == "true") exec.clear();
            }
            if (exec.isEmpty()) continue;
            QString _lowName = name.toLower();
            QString _lowExec = exec.toLower();
            if (_lowName.contains("picom") || _lowExec.contains("picom")) continue;
            if (_lowName.contains("xterm") || _lowExec.contains("xterm")) continue;
            if (nameRu.isEmpty()) nameRu = name;
            if (nameEn.isEmpty()) nameEn = name;
            if (nameEn.isEmpty()) nameEn = nameRu;
            apps.push_back({nameRu, nameEn, resolveIconPath(icon.isEmpty() ? QString("application-x-executable") : icon), exec, categories});
        }
    }
    std::sort(apps.begin(), apps.end(), [](const AppEntry&a, const AppEntry&b){
        return a.nameEn.toLower() < b.nameEn.toLower();
    });
    m_apps->setApps(apps);
}

void Backend::loadWindows() {
    m_openWindows.clear();
    // Read _NET_CLIENT_LIST via X11
    Display *dpy = XOpenDisplay(nullptr);
    if (!dpy) { emit openWindowsChanged(); return; }
    Window root = DefaultRootWindow(dpy);
    Atom netClientList = XInternAtom(dpy, "_NET_CLIENT_LIST", True);
    Atom netWmName = XInternAtom(dpy, "_NET_WM_NAME", True);
    Atom utf8 = XInternAtom(dpy, "UTF8_STRING", True);
    Atom actual; int format; unsigned long nitems, bytes;
    unsigned char *data = nullptr;
    if (netClientList != None && XGetWindowProperty(dpy, root, netClientList, 0, 1024, False, XA_WINDOW,
            &actual, &format, &nitems, &bytes, &data) == Success && data) {
        Window *wins = (Window*)data;
        for (unsigned long i = 0; i < nitems; i++) {
            // title
            char *title = nullptr;
            Atom a2; int f2; unsigned long n2, b2; unsigned char *d2 = nullptr;
            QString t;
            if (XGetWindowProperty(dpy, wins[i], netWmName, 0, 1024, False, utf8, &a2, &f2, &n2, &b2, &d2) == Success && d2) {
                t = QString::fromUtf8((char*)d2);
                XFree(d2);
            } else if (XFetchName(dpy, wins[i], &title)) {
                if (title) { t = QString::fromLocal8Bit(title); XFree(title); }
            }
            if (t.isEmpty()) t = "Window";
            QVariantMap m;
            m["id"] = (qlonglong)wins[i];
            m["title"] = t;
            m_openWindows.append(m);
        }
        XFree(data);
    }
    XCloseDisplay(dpy);
    emit openWindowsChanged();
}
