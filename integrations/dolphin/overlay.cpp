#include <KOverlayIconPlugin>
#include <QDir>
#include <QFile>
#include <QFileSystemWatcher>
#include <QHash>
#include <QSet>
#include <QStandardPaths>
#include <QUrl>

namespace {

struct Folder {
    QString root;
    bool synced = false;
    bool syncing = false;
    QSet<QString> skipped;
    QStringList pending;
    QStringList failed;
};

bool inside(const QString &path, const QString &parent)
{
    return path == parent || path.startsWith(parent.endsWith(u'/') ? parent : parent + u'/');
}

bool related(const QString &path, const QStringList &others)
{
    for (const QString &other : others) {
        if (inside(path, other) || inside(other, path)) {
            return true;
        }
    }
    return false;
}

}

class DriveBridgeOverlay : public KOverlayIconPlugin
{
    Q_OBJECT
    Q_PLUGIN_METADATA(IID "org.kde.overlayicon.drivebridge" FILE "overlay.json")

public:
    DriveBridgeOverlay()
        : directory(QStandardPaths::writableLocation(QStandardPaths::RuntimeLocation))
        , file(directory + QStringLiteral("/drivebridge.status"))
    {
        watcher.addPath(directory);
        connect(&watcher, &QFileSystemWatcher::directoryChanged, this, &DriveBridgeOverlay::reload);
        reload();
    }

    QStringList getOverlays(const QUrl &item) override
    {
        if (!item.isLocalFile()) {
            return {};
        }
        const QStringList overlays = overlaysFor(item.toLocalFile());
        if (shown.size() >= 4000) {
            shown.clear();
        }
        shown.insert(item, overlays);
        return overlays;
    }

private:
    void reload()
    {
        QFile source(file);
        const QByteArray next = source.open(QIODevice::ReadOnly) ? source.readAll() : QByteArray();
        if (next == content) {
            return;
        }
        content = next;
        parse();
        for (auto item = shown.begin(); item != shown.end(); ++item) {
            const QStringList overlays = overlaysFor(item.key().toLocalFile());
            if (overlays != item.value()) {
                item.value() = overlays;
                Q_EMIT overlaysChanged(item.key(), overlays);
            }
        }
    }

    void parse()
    {
        folders.clear();
        const QStringList lines = QString::fromUtf8(content).split(u'\n', Qt::SkipEmptyParts);
        for (const QString &line : lines) {
            const QStringList fields = line.split(u'\t');
            if (fields.size() == 4 && fields[0] == u"F") {
                folders.append({fields[1], fields[2] == u"1", fields[3] == u"1", {}, {}, {}});
            } else if (fields.size() == 2 && !folders.isEmpty()) {
                if (fields[0] == u"S") {
                    folders.last().skipped.insert(fields[1]);
                } else if (fields[0] == u"P") {
                    folders.last().pending.append(fields[1]);
                } else if (fields[0] == u"E") {
                    folders.last().failed.append(fields[1]);
                }
            }
        }
    }

    QStringList overlaysFor(const QString &path) const
    {
        for (const Folder &folder : folders) {
            if (!inside(path, folder.root)) {
                continue;
            }
            for (qsizetype end = path.size(); end > 0; end = path.lastIndexOf(u'/', end - 1)) {
                if (folder.skipped.contains(path.left(end))) {
                    return {};
                }
            }
            if (related(path, folder.failed)) {
                return {QStringLiteral("emblem-drivebridge-error")};
            }
            if (related(path, folder.pending) || (!folder.synced && folder.syncing)) {
                return {QStringLiteral("emblem-drivebridge-syncing")};
            }
            if (folder.synced) {
                return {QStringLiteral("emblem-drivebridge-synced")};
            }
            break;
        }
        return {};
    }

    const QString directory;
    const QString file;
    QFileSystemWatcher watcher;
    QByteArray content;
    QList<Folder> folders;
    QHash<QUrl, QStringList> shown;
};

#include "overlay.moc"
