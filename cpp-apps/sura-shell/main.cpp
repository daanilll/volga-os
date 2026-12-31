#include <QGuiApplication>
#include <QQmlApplicationEngine>
#include <QQmlContext>
#include <QQmlError>
#include <QList>
#include <QDebug>
#include <QWindow>
#include <QDebug>
#include "backend.h"
#include <X11/Xlib.h>
#include <X11/Xatom.h>
#undef False
#undef True

static void setNetWmWindowType(const QString &title, const char *typeAtomName) {
    Display *dpy = XOpenDisplay(nullptr);
    if (!dpy)
        return;
    for (QWindow *w : QGuiApplication::topLevelWindows()) {
        if (w->title() != title)
            continue;
        Atom netWmWindowType = XInternAtom(dpy, "_NET_WM_WINDOW_TYPE", 0);
        Atom desiredType = XInternAtom(dpy, typeAtomName, 0);
        w->hide();
        WId xid = w->winId();
        XChangeProperty(dpy, xid, netWmWindowType, XA_ATOM, 32, PropModeReplace,
                        reinterpret_cast<unsigned char *>(&desiredType), 1);
        XFlush(dpy);
        w->show();
    }
    XFlush(dpy);
    XCloseDisplay(dpy);
}

#include <QSurfaceFormat>

int main(int argc, char *argv[]) {
    QSurfaceFormat format;
    format.setAlphaBufferSize(8);
    QSurfaceFormat::setDefaultFormat(format);
    QGuiApplication app(argc, argv);
    app.setApplicationName("sura-shell");
    app.setApplicationDisplayName("Sura Shell");

    Backend backend;
    QQmlApplicationEngine engine;
    QObject::connect(&engine, &QQmlApplicationEngine::warnings, [](const QList<QQmlError> &warnings) {
        for (const QQmlError &warning : warnings)
            qWarning() << "QML warning:" << warning.toString();
    });
    engine.rootContext()->setContextProperty("backend", &backend);
    engine.load(QUrl(QStringLiteral("qrc:/qml/main.qml")));

    if (engine.rootObjects().isEmpty()) {
        qWarning() << "QML failed to load; no root objects";
        return -1;
    }

    // Set _NET_WM_WINDOW_TYPE before mapping, then show.
    XSetErrorHandler([](Display*, XErrorEvent*) -> int { return 0; });
    Display *dpy = XOpenDisplay(nullptr);
    if (dpy) {
        for (QWindow *w : QGuiApplication::topLevelWindows()) {
            WId xid = w->winId();
            qDebug() << "window" << w->title() << "xid" << xid;
            Atom netWmWindowType = XInternAtom(dpy, "_NET_WM_WINDOW_TYPE", 0);
            const char *typeName = (w->title() == QStringLiteral("sura-desktop"))
                                       ? "_NET_WM_WINDOW_TYPE_DESKTOP"
                                       : "_NET_WM_WINDOW_TYPE_DOCK";
            Atom desiredType = XInternAtom(dpy, typeName, 0);
            XChangeProperty(dpy, xid, netWmWindowType, XA_ATOM, 32, PropModeReplace,
                            reinterpret_cast<unsigned char *>(&desiredType), 1);
            XFlush(dpy);
            w->show();
        }
        XCloseDisplay(dpy);
    }

    return app.exec();
}
