#ifndef BACKEND_H
#define BACKEND_H

#include <QObject>
#include <QAbstractListModel>
#include <QString>
#include <QStringList>
#include <QVariantList>

struct DesktopIcon {
    QString id;
    QString label;
    QString icon;
    QString path;
    QString kind;
};

class DesktopIconModel : public QAbstractListModel {
    Q_OBJECT
public:
    enum Roles { IdRole=Qt::UserRole+1, LabelRole, IconRole, PathRole, KindRole };
    explicit DesktopIconModel(QObject *parent=nullptr);
    int rowCount(const QModelIndex &parent=QModelIndex()) const override;
    QVariant data(const QModelIndex &index, int role) const override;
    QHash<int,QByteArray> roleNames() const override;
    void setIcons(const QVector<DesktopIcon>& icons);
private:
    QVector<DesktopIcon> m_icons;
};

struct AppEntry {
    QString nameRu;
    QString nameEn;
    QString icon;
    QString exec;
    QString categories;
};

class AppModel : public QAbstractListModel {
    Q_OBJECT
public:
    enum Roles { NameRole=Qt::UserRole+1, NameRuRole, NameEnRole, IconRole, ExecRole, CategoriesRole };
    explicit AppModel(QObject *parent=nullptr);
    int rowCount(const QModelIndex &parent=QModelIndex()) const override;
    QVariant data(const QModelIndex &index, int role) const override;
    QHash<int,QByteArray> roleNames() const override;
    void setApps(const QVector<AppEntry>& apps);
    Q_INVOKABLE void launch(int index);
private:
    QVector<AppEntry> m_apps;
};

class Backend : public QObject {
    Q_OBJECT
    Q_PROPERTY(QString language READ language WRITE setLanguage NOTIFY languageChanged)
    Q_PROPERTY(QObject* desktopIcons READ desktopIcons CONSTANT)
    Q_PROPERTY(QObject* apps READ apps CONSTANT)
    Q_PROPERTY(QVariantList openWindows READ openWindows NOTIFY openWindowsChanged)
public:
    explicit Backend(QObject *parent=nullptr);
    QString language() const { return m_language; }
    void setLanguage(const QString &lang);
    QObject* desktopIcons() const { return m_desktopIcons; }
    QObject* apps() const { return m_apps; }
    QVariantList openWindows() const { return m_openWindows; }

    Q_INVOKABLE QString text(const QString &key) const;
    Q_INVOKABLE void launchCommand(const QString &cmd);
    Q_INVOKABLE QString calculate(const QString &expr) const;
    Q_INVOKABLE QString resolveIcon(const QString &name) const;
    Q_INVOKABLE void refreshDesktop();
    Q_INVOKABLE void refreshApps();
    Q_INVOKABLE void refreshWindows();
    Q_INVOKABLE int appCount() const;

signals:
    void languageChanged();
    void openWindowsChanged();

private:
    QString m_language = "ru";
    DesktopIconModel *m_desktopIcons;
    AppModel *m_apps;
    QVariantList m_openWindows;
    void loadDesktopIcons();
    void loadApps();
    void loadWindows();
};

#endif
