#include <QApplication>
#include <QWidget>
#include <QLabel>
#include <QPushButton>
#include <QHBoxLayout>
#include <QPainter>
#include <QMouseEvent>
#include <QSocketNotifier>
#include <QTimer>

#include <X11/Xlib.h>
#include <X11/Xatom.h>
#include <X11/Xutil.h>
#include <X11/Xproto.h>

#include <xcb/xcb.h>

#include <algorithm>
#include <cstdio>
#include <cstdlib>
#include <cstring>
#include <map>
#include <set>
#include <string>
#include <vector>

static const int TOP_BAR = 0;
static const int DOCK_H = 68;
static const int TITLE_H = 28;

struct Client {
    Window id = 0;
    Window frame = 0;
    QWidget *frameWidget = nullptr;
    bool csd = false;
    bool maximized = false;
    int savedX = 0, savedY = 0, savedW = 0, savedH = 0;
    std::string title;
};

class Wm;

static Display *g_dpy = nullptr;
static int g_screen = 0;
static Window g_root = 0;
static int g_sw = 0, g_sh = 0;
struct IWm {
    virtual void minimizeClient(Window) = 0;
    virtual void toggleMaximize(Window) = 0;
    virtual void closeClient(Window) = 0;
    virtual void syncClientGeometry(Window) = 0;
    virtual ~IWm() = default;
};

static IWm *g_wm = nullptr;

Atom a_net_supported;
Atom a_net_client_list;
Atom a_net_active_window;
Atom a_net_number_of_desktops;
Atom a_net_current_desktop;
Atom a_net_wm_desktop;
Atom a_net_wm_state;
Atom a_net_wm_state_max_h;
Atom a_net_wm_state_max_v;
Atom a_net_wm_state_hidden;
Atom a_net_wm_window_type;
Atom a_net_wm_window_type_desktop;
Atom a_net_wm_window_type_dock;
Atom a_net_wm_window_type_normal;
Atom a_net_wm_name;
Atom a_net_close_window;
Atom a_wm_protocols;
Atom a_wm_delete_window;
Atom a_wm_change_state;
Atom a_motif_wm_hints;
Atom a_gtk_frame_extents;
Atom a_utf8_string;

std::map<Window, Client> g_clients;
std::set<Window> g_frames;

// ---------- helpers ----------

static Atom intern(const char *name, Bool only_if_exists = False) {
    return XInternAtom(g_dpy, name, only_if_exists);
}

static std::string getWindowTitle(Window w) {
    char *name = nullptr;
    if (XFetchName(g_dpy, w, &name) && name) {
        std::string s(name);
        XFree(name);
        return s;
    }
    return std::string();
}

static bool isCsd(Window w) {
    // _GTK_FRAME_EXTENTS
    Atom type = None;
    int format = 0;
    unsigned long nitems = 0, bytes = 0;
    unsigned char *data = nullptr;
    if (XGetWindowProperty(g_dpy, w, a_gtk_frame_extents, 0, 4, False,
                           AnyPropertyType, &type, &format, &nitems, &bytes, &data) == Success) {
        if (data && nitems > 0) {
            XFree(data);
            return true;
        }
        if (data) XFree(data);
    }
    // _MOTIF_WM_HINTS
    data = nullptr; nitems = 0; bytes = 0; type = None; format = 0;
    if (XGetWindowProperty(g_dpy, w, a_motif_wm_hints, 0, 5, False,
                           AnyPropertyType, &type, &format, &nitems, &bytes, &data) == Success) {
        if (data && nitems >= 3 && format == 32) {
            unsigned long *vals = (unsigned long *)data;
            if ((vals[0] & 2) && vals[2] == 0) {
                XFree(data);
                return true;
            }
        }
        if (data) XFree(data);
    }
    return false;
}

static bool isDesktopOrDock(Window w) {
    Atom type = None;
    int format = 0;
    unsigned long nitems = 0, bytes = 0;
    unsigned char *data = nullptr;
    if (XGetWindowProperty(g_dpy, w, a_net_wm_window_type, 0, 4, False,
                           XA_ATOM, &type, &format, &nitems, &bytes, &data) == Success) {
        if (data && nitems > 0) {
            Atom *atoms = (Atom *)data;
            for (unsigned long i = 0; i < nitems; i++) {
                if (atoms[i] == a_net_wm_window_type_desktop || atoms[i] == a_net_wm_window_type_dock) {
                    XFree(data);
                    return true;
                }
            }
            XFree(data);
        }
    }
    return false;
}

static void setCardinal(Window w, Atom prop, long value) {
    XChangeProperty(g_dpy, w, prop, XA_CARDINAL, 32, PropModeReplace,
                    (unsigned char *)&value, 1);
}

static void setWorkarea() {
    long work[4] = {0, 0, g_sw, g_sh - 68};
    if (work[3] < 100) work[3] = g_sh;
    XChangeProperty(g_dpy, g_root, XInternAtom(g_dpy, "_NET_WORKAREA", False),
                    XA_CARDINAL, 32, PropModeReplace, (unsigned char *)work, 4);
}


// ---------- Frame widget ----------

class Frame : public QWidget {
    Q_OBJECT
public:
    Frame(Window client, const std::string &title, QWidget *parent = nullptr)
        : QWidget(parent, Qt::FramelessWindowHint | Qt::X11BypassWindowManagerHint),
          m_client(client), m_title(QString::fromStdString(title)) {
        setAttribute(Qt::WA_NativeWindow, true);
        setAttribute(Qt::WA_QuitOnClose, false);
        createWinId();
        // override_redirect is set by X11BypassWindowManagerHint in Qt? ensure:
        XSetWindowAttributes swa;
        swa.override_redirect = True;
        XChangeWindowAttributes(g_dpy, (Window)winId(), CWOverrideRedirect, &swa);

        auto *layout = new QHBoxLayout(this);
        layout->setContentsMargins(8, 0, 4, 0);
        layout->setSpacing(4);

        m_label = new QLabel(m_title, this);
        m_label->setStyleSheet("color: #e6e6e6; font-weight: 600;");
        layout->addWidget(m_label, 1);

        m_btnMin = new QPushButton("—", this);
        m_btnMax = new QPushButton("□", this);
        m_btnClose = new QPushButton("×", this);
        for (auto *b : {m_btnMin, m_btnMax, m_btnClose}) {
            b->setFixedSize(24, 20);
            b->setStyleSheet("QPushButton{color:#e6e6e6;border:none;background:transparent;}"
                             "QPushButton:hover{background:rgba(255,255,255,0.12);border-radius:4px;}");
        }
        m_btnClose->setStyleSheet("QPushButton{color:#e6e6e6;border:none;background:transparent;}"
                                  "QPushButton:hover{background:#c0392b;border-radius:4px;}");
        layout->addWidget(m_btnMin);
        layout->addWidget(m_btnMax);
        layout->addWidget(m_btnClose);

        setFixedHeight(TITLE_H);
        setStyleSheet("background: qlineargradient(x1:0,y1:0,x2:0,y2:1, stop:0 #2a2f3a, stop:1 #1f2430);"
                     "border-bottom: 1px solid rgba(255,255,255,0.08);");

        connect(m_btnMin, &QPushButton::clicked, this, [this]() { if (g_wm) g_wm->minimizeClient(m_client); });
        connect(m_btnMax, &QPushButton::clicked, this, [this]() { if (g_wm) g_wm->toggleMaximize(m_client); });
        connect(m_btnClose, &QPushButton::clicked, this, [this]() { if (g_wm) g_wm->closeClient(m_client); });
    }

    Window clientWindow() const { return m_client; }
    void setTitle(const QString &t) { m_label->setText(t); }

protected:
    void mousePressEvent(QMouseEvent *e) override {
        if (e->button() == Qt::LeftButton) {
            m_dragging = true;
            m_dragOffset = e->globalPosition().toPoint() - frameGeometry().topLeft();
        }
    }
    void mouseMoveEvent(QMouseEvent *e) override {
        if (m_dragging) {
            move(e->globalPosition().toPoint() - m_dragOffset);
            if (g_wm) g_wm->syncClientGeometry(m_client);
        }
    }
    void mouseReleaseEvent(QMouseEvent *) override { m_dragging = false; }
    void mouseDoubleClickEvent(QMouseEvent *) override {
        if (g_wm) g_wm->toggleMaximize(m_client);
    }

private:
    Window m_client;
    QString m_title;
    QLabel *m_label;
    QPushButton *m_btnMin, *m_btnMax, *m_btnClose;
    bool m_dragging = false;
    QPoint m_dragOffset;
};

// ---------- Wm ----------

class Wm : public QObject, public IWm {
    Q_OBJECT
public:
    Wm(Display *dpy, int screen, QApplication *app)
        : QObject(nullptr), m_dpy(dpy), m_screen(screen), m_app(app) {
        g_wm = this;
    }

    void init() {
        m_root = RootWindow(m_dpy, m_screen);
        g_root = m_root;
        g_sw = DisplayWidth(m_dpy, m_screen);
        g_sh = DisplayHeight(m_dpy, m_screen);
        m_sw = g_sw; m_sh = g_sh;

        // atoms
        a_net_supported = intern("_NET_SUPPORTED");
        a_net_client_list = intern("_NET_CLIENT_LIST");
        a_net_active_window = intern("_NET_ACTIVE_WINDOW");
        a_net_number_of_desktops = intern("_NET_NUMBER_OF_DESKTOPS");
        a_net_current_desktop = intern("_NET_CURRENT_DESKTOP");
        a_net_wm_desktop = intern("_NET_WM_DESKTOP");
        a_net_wm_state = intern("_NET_WM_STATE");
        a_net_wm_state_max_h = intern("_NET_WM_STATE_MAXIMIZED_HORZ");
        a_net_wm_state_max_v = intern("_NET_WM_STATE_MAXIMIZED_VERT");
        a_net_wm_state_hidden = intern("_NET_WM_STATE_HIDDEN");
        a_net_wm_window_type = intern("_NET_WM_WINDOW_TYPE");
        a_net_wm_window_type_desktop = intern("_NET_WM_WINDOW_TYPE_DESKTOP");
        a_net_wm_window_type_dock = intern("_NET_WM_WINDOW_TYPE_DOCK");
        a_net_wm_window_type_normal = intern("_NET_WM_WINDOW_TYPE_NORMAL");
        a_net_wm_name = intern("_NET_WM_NAME");
        a_net_close_window = intern("_NET_CLOSE_WINDOW");
        a_wm_protocols = intern("WM_PROTOCOLS");
        a_wm_delete_window = intern("WM_DELETE_WINDOW");
        a_wm_change_state = intern("WM_CHANGE_STATE");
        a_motif_wm_hints = intern("_MOTIF_WM_HINTS");
        a_gtk_frame_extents = intern("_GTK_FRAME_EXTENTS");
        a_utf8_string = intern("UTF8_STRING");

        // select root events
        XSelectInput(m_dpy, m_root, SubstructureRedirectMask | SubstructureNotifyMask | PropertyChangeMask);
        // EWMH root
        Atom supported[] = {
            a_net_supported, a_net_client_list, a_net_active_window,
            a_net_number_of_desktops, a_net_current_desktop, a_net_wm_desktop,
            a_net_wm_state, a_net_wm_state_max_h, a_net_wm_state_max_v,
            a_net_wm_state_hidden, a_net_wm_window_type, a_net_wm_window_type_desktop,
            a_net_wm_window_type_dock, a_net_wm_window_type_normal, a_net_wm_name,
            a_net_close_window,
        };
        XChangeProperty(m_dpy, m_root, a_net_supported, XA_ATOM, 32, PropModeReplace,
                        (unsigned char *)supported, sizeof(supported)/sizeof(supported[0]));
        long nd = 1;
        XChangeProperty(m_dpy, m_root, a_net_number_of_desktops, XA_CARDINAL, 32, PropModeReplace,
                        (unsigned char *)&nd, 1);
        long cd = 0;
        XChangeProperty(m_dpy, m_root, a_net_current_desktop, XA_CARDINAL, 32, PropModeReplace,
                        (unsigned char *)&cd, 1);
        setWorkarea();
        XFlush(m_dpy);
    }

    void runEventLoop() {
        int fd = ConnectionNumber(m_dpy);
        QSocketNotifier notifier(fd, QSocketNotifier::Read, this);
        connect(&notifier, &QSocketNotifier::activated, this, [this](int){ processXEvents(); });
        // poll timer backup
        QTimer t;
        connect(&t, &QTimer::timeout, this, [this](){ processXEvents(); });
        t.start(50);
        m_app->exec();
    }

    void processXEvents() {
        while (XPending(m_dpy)) {
            XEvent e;
            XNextEvent(m_dpy, &e);
            switch (e.type) {
                case MapRequest: handleMapRequest(e.xmaprequest); break;
                case ConfigureRequest: handleConfigureRequest(e.xconfigurerequest); break;
                case ClientMessage: handleClientMessage(e.xclient); break;
                case DestroyNotify: handleDestroy(e.xdestroywindow); break;
                case UnmapNotify: handleUnmap(e.xunmap); break;
                default: break;
            }
        }
    }

    void handleMapRequest(XMapRequestEvent &ev) {
        Window w = ev.window;
        XWindowAttributes attr;
        if (!XGetWindowAttributes(m_dpy, w, &attr)) return;
        if (attr.override_redirect) {
            XMapWindow(m_dpy, w);
            XFlush(m_dpy);
            return;
        }
        // desktop window: full screen, bottom layer
        Atom type = None;
        int format = 0;
        unsigned long nitems = 0, bytes = 0;
        unsigned char *data = nullptr;
        bool isDesktop = false, isDock = false;
        if (XGetWindowProperty(m_dpy, w, a_net_wm_window_type, 0, 4, False,
                               XA_ATOM, &type, &format, &nitems, &bytes, &data) == Success) {
            if (data && nitems > 0) {
                Atom *atoms = (Atom *)data;
                for (unsigned long i = 0; i < nitems; i++) {
                    if (atoms[i] == a_net_wm_window_type_desktop) isDesktop = true;
                    if (atoms[i] == a_net_wm_window_type_dock) isDock = true;
                }
            }
            if (data) XFree(data);
        }
        if (isDesktop) {
            XMoveResizeWindow(m_dpy, w, 0, 0, m_sw, m_sh);
            XMapWindow(m_dpy, w);
            XLowerWindow(m_dpy, w);
            XFlush(m_dpy);
            return;
        }
        if (isDock) {
            XMapWindow(m_dpy, w);
            XRaiseWindow(m_dpy, w);
            XFlush(m_dpy);
            return;
        }
        if (isCsd(w)) {
            std::string title = getWindowTitle(w);
            int workH = m_sh - TOP_BAR - DOCK_H;
            bool firefox = false;
            std::string lower = title;
            std::transform(lower.begin(), lower.end(), lower.begin(), ::tolower);
            if (lower.find("firefox") != std::string::npos) firefox = true;
            int x, y, ww, hh;
            if (firefox) {
                x = 0; y = TOP_BAR; ww = m_sw; hh = workH;
            } else {
                ww = std::min((int)attr.width, m_sw * 8 / 10);
                if (ww < 640) ww = std::min(640, m_sw);
                hh = std::min((int)attr.height, workH * 8 / 10);
                if (hh < 420) hh = std::min(420, workH);
                x = (m_sw - ww) / 2;
                y = TOP_BAR + (workH - hh) / 2;
                if (y < TOP_BAR) y = TOP_BAR;
            }
            XMoveResizeWindow(m_dpy, w, x, y, ww, hh);
            XMapWindow(m_dpy, w);
            Client c;
            c.id = w; c.frame = 0; c.frameWidget = nullptr; c.csd = true;
            c.maximized = firefox;
            c.savedX = attr.x; c.savedY = attr.y; c.savedW = attr.width; c.savedH = attr.height;
            c.title = title;
            g_clients[w] = c;
            if (firefox) {
                Atom states[] = {a_net_wm_state_max_h, a_net_wm_state_max_v};
                XChangeProperty(m_dpy, w, a_net_wm_state, XA_ATOM, 32, PropModeReplace,
                                (unsigned char *)states, 2);
            }
            XFlush(m_dpy);
            return;
        }

        // normal window
        std::string title = getWindowTitle(w);
        int cw = attr.width > 0 ? attr.width : 640;
        int ch = attr.height > 0 ? attr.height : 420;
        int workH = m_sh - TOP_BAR - DOCK_H;
        if (cw > m_sw * 8 / 10) cw = m_sw * 8 / 10;
        if (ch > workH * 8 / 10) ch = workH * 8 / 10;
        if (cw < 320) cw = 320;
        if (ch < 200) ch = 200;
        int x = (m_sw - cw) / 2;
        int y = TOP_BAR + (workH - ch) / 2;
        if (y < TOP_BAR) y = TOP_BAR;

        Frame *frame = new Frame(w, title);
        frame->setGeometry(x, y, cw, ch + TITLE_H);
        frame->createWinId();
        Window frameWin = (Window)frame->winId();
        // ensure override redirect
        XSetWindowAttributes swa;
        swa.override_redirect = True;
        XChangeWindowAttributes(m_dpy, frameWin, CWOverrideRedirect, &swa);

        frame->show();
        XFlush(m_dpy);

        XReparentWindow(m_dpy, w, frameWin, 0, TITLE_H);
        XResizeWindow(m_dpy, w, cw, ch);
        XMapWindow(m_dpy, w);
        XFlush(m_dpy);

        Client c;
        c.id = w; c.frame = frameWin; c.frameWidget = frame; c.csd = false;
        c.maximized = false;
        c.savedX = x; c.savedY = y; c.savedW = cw; c.savedH = ch;
        c.title = title;
        g_clients[w] = c;
        g_frames.insert(frameWin);
    }

    void handleConfigureRequest(XConfigureRequestEvent &ev) {
        Window w = ev.window;
        auto it = g_clients.find(w);
        if (it == g_clients.end()) {
            XWindowChanges wc;
            wc.x = ev.x; wc.y = ev.y; wc.width = ev.width; wc.height = ev.height;
            wc.border_width = ev.border_width;
            wc.sibling = ev.above; wc.stack_mode = ev.detail;
            XConfigureWindow(m_dpy, w, ev.value_mask, &wc);
            XFlush(m_dpy);
            return;
        }
        Client &c = it->second;
        if (c.csd) {
            XWindowChanges wc;
            wc.x = ev.x; wc.y = ev.y; wc.width = ev.width; wc.height = ev.height;
            XConfigureWindow(m_dpy, w, ev.value_mask & (CWX|CWY|CWWidth|CWHeight), &wc);
            XFlush(m_dpy);
            return;
        }
        // normal: resize frame and client
        int nw = ev.width > 0 ? ev.width : c.savedW;
        int nh = ev.height > 0 ? ev.height : c.savedH;
        if (c.frameWidget) {
            c.frameWidget->resize(nw, nh + TITLE_H);
        }
        XResizeWindow(m_dpy, w, nw, nh);
        XFlush(m_dpy);
    }

    void handleClientMessage(XClientMessageEvent &ev) {
        Window w = ev.window;
        if (ev.message_type == a_net_active_window) {
            activate(w);
        } else if (ev.message_type == a_net_close_window) {
            closeClient(w);
        } else if (ev.message_type == a_wm_change_state) {
            if (ev.data.l[0] == IconicState) {
                minimizeClient(w);
            }
        } else if (ev.message_type == a_net_wm_state) {
            long action = ev.data.l[0];
            Atom a1 = (Atom)ev.data.l[1];
            Atom a2 = (Atom)ev.data.l[2];
            bool hasMax = (a1 == a_net_wm_state_max_h || a1 == a_net_wm_state_max_v ||
                           a2 == a_net_wm_state_max_h || a2 == a_net_wm_state_max_v);
            bool hasHidden = (a1 == a_net_wm_state_hidden || a2 == a_net_wm_state_hidden);
            auto it = g_clients.find(w);
            if (it == g_clients.end()) return;
            Client &c = it->second;
            if (hasMax) {
                bool currently = c.maximized;
                bool want = currently;
                if (action == 1) want = true;
                else if (action == 0) want = false;
                else if (action == 2) want = !currently;
                if (want != currently) {
                    if (want) maximizeClient(w);
                    else unmaximizeClient(w);
                }
            }
            if (hasHidden) {
                if (action != 0) minimizeClient(w);
                else {
                    if (c.csd) XMapWindow(m_dpy, w);
                    else if (c.frameWidget) c.frameWidget->show();
                    XFlush(m_dpy);
                }
            }
        }
    }

    void handleDestroy(XDestroyWindowEvent &ev) {
        Window w = ev.window;
        auto it = g_clients.find(w);
        if (it != g_clients.end()) {
            if (it->second.frameWidget) {
                it->second.frameWidget->deleteLater();
            }
            g_clients.erase(it);
        }
        g_frames.erase(w);
    }

    void handleUnmap(XUnmapEvent &ev) {
        // keep simple
    }

    void activate(Window w) {
        auto it = g_clients.find(w);
        if (it == g_clients.end()) return;
        if (it->second.csd) {
            XMapWindow(m_dpy, w);
            XRaiseWindow(m_dpy, w);
        } else if (it->second.frameWidget) {
            it->second.frameWidget->raise();
            it->second.frameWidget->activateWindow();
        }
        XSetInputFocus(m_dpy, w, RevertToPointerRoot, CurrentTime);
        long lw = (long)w;
        XChangeProperty(m_dpy, m_root, a_net_active_window, XA_WINDOW, 32, PropModeReplace,
                        (unsigned char *)&lw, 1);
        XFlush(m_dpy);
    }

    void minimizeClient(Window w) {
        auto it = g_clients.find(w);
        if (it == g_clients.end()) return;
        Client &c = it->second;
        if (c.csd) {
            XUnmapWindow(m_dpy, w);
            Atom states[] = {a_net_wm_state_hidden};
            XChangeProperty(m_dpy, w, a_net_wm_state, XA_ATOM, 32, PropModeReplace,
                            (unsigned char *)states, 1);
        } else if (c.frameWidget) {
            c.frameWidget->hide();
        }
        XFlush(m_dpy);
    }

    void maximizeClient(Window w) {
        auto it = g_clients.find(w);
        if (it == g_clients.end()) return;
        Client &c = it->second;
        int workH = m_sh - TOP_BAR - DOCK_H;
        if (!c.maximized) {
            if (c.csd) {
                XWindowAttributes a;
                XGetWindowAttributes(m_dpy, w, &a);
                c.savedX = a.x; c.savedY = a.y; c.savedW = a.width; c.savedH = a.height;
            } else if (c.frameWidget) {
                QRect g = c.frameWidget->geometry();
                c.savedX = g.x(); c.savedY = g.y(); c.savedW = g.width(); c.savedH = g.height() - TITLE_H;
            }
        }
        if (c.csd) {
            XMoveResizeWindow(m_dpy, w, 0, TOP_BAR, m_sw, workH);
        } else if (c.frameWidget) {
            c.frameWidget->setGeometry(0, TOP_BAR, m_sw, workH + TITLE_H);
            XMoveResizeWindow(m_dpy, w, 0, TITLE_H, m_sw, workH);
        }
        c.maximized = true;
        Atom states[] = {a_net_wm_state_max_h, a_net_wm_state_max_v};
        Window target = c.csd ? w : w;
        XChangeProperty(m_dpy, target, a_net_wm_state, XA_ATOM, 32, PropModeReplace,
                        (unsigned char *)states, 2);
        XFlush(m_dpy);
    }

    void unmaximizeClient(Window w) {
        auto it = g_clients.find(w);
        if (it == g_clients.end()) return;
        Client &c = it->second;
        if (c.csd) {
            XMoveResizeWindow(m_dpy, w, c.savedX, c.savedY, c.savedW, c.savedH);
        } else if (c.frameWidget) {
            c.frameWidget->setGeometry(c.savedX, c.savedY, c.savedW, c.savedH + TITLE_H);
            XMoveResizeWindow(m_dpy, w, 0, TITLE_H, c.savedW, c.savedH);
        }
        c.maximized = false;
        XDeleteProperty(m_dpy, w, a_net_wm_state);
        XFlush(m_dpy);
    }

    void toggleMaximize(Window w) {
        auto it = g_clients.find(w);
        if (it == g_clients.end()) return;
        if (it->second.maximized) unmaximizeClient(w);
        else maximizeClient(w);
    }

    void closeClient(Window w) {
        auto it = g_clients.find(w);
        if (it == g_clients.end()) {
            XDestroyWindow(m_dpy, w);
            XFlush(m_dpy);
            return;
        }
        // WM_DELETE_WINDOW
        Atom *protocols = nullptr;
        int count = 0;
        if (XGetWMProtocols(m_dpy, w, &protocols, &count)) {
            for (int i = 0; i < count; i++) {
                if (protocols[i] == a_wm_delete_window) {
                    XEvent ev;
                    memset(&ev, 0, sizeof(ev));
                    ev.type = ClientMessage;
                    ev.xclient.window = w;
                    ev.xclient.message_type = a_wm_protocols;
                    ev.xclient.format = 32;
                    ev.xclient.data.l[0] = (long)a_wm_delete_window;
                    ev.xclient.data.l[1] = CurrentTime;
                    XSendEvent(m_dpy, w, False, NoEventMask, &ev);
                    XFlush(m_dpy);
                    if (protocols) XFree(protocols);
                    return;
                }
            }
            if (protocols) XFree(protocols);
        }
        XDestroyWindow(m_dpy, w);
        XFlush(m_dpy);
    }

    void syncClientGeometry(Window w) {
        auto it = g_clients.find(w);
        if (it == g_clients.end()) return;
        Client &c = it->second;
        if (c.frameWidget && !c.maximized) {
            QRect g = c.frameWidget->geometry();
            c.savedX = g.x(); c.savedY = g.y(); c.savedW = g.width(); c.savedH = g.height() - TITLE_H;
        }
    }

private:
    Display *m_dpy;
    int m_screen;
    QApplication *m_app;
    Window m_root;
    int m_sw, m_sh;
};

// ---------- main ----------

int main(int argc, char **argv) {
    // open own X connection for WM
    g_dpy = XOpenDisplay(nullptr);
    if (!g_dpy) {
        fprintf(stderr, "sura-wm: cannot open display\n");
        return 1;
    }
    g_screen = DefaultScreen(g_dpy);
    g_sw = DisplayWidth(g_dpy, g_screen);
    g_sh = DisplayHeight(g_dpy, g_screen);
    g_root = RootWindow(g_dpy, g_screen);

    QApplication app(argc, argv);

    Wm wm(g_dpy, g_screen, &app);
    wm.init();

    // X error handler
    XSetErrorHandler([](Display*, XErrorEvent*) -> int { return 0; });

    wm.runEventLoop();
    return 0;
}

#include "main.moc"
