"""Build the per-user x64 MSI with CPython 3.11/3.12 on Windows.
Usage: python packaging/build_windowsos_msi.py path/to/arcdockwin.exe output.msi
"""
import subprocess
import sys
import tomllib
from pathlib import Path

import msilib as msi
from msilib import schema, sequence

VERSION = "0.5.18"
PRODUCT = "{6AEE45D9-E763-43CA-9A47-D0D0286CD096}"
UPGRADE = "{5B75B494-6C9E-4AFC-96CE-9A44354BC9BD}"
COMPONENT = "{1F2C5AAA-9600-404A-906C-DC429A9FA489}"


def build(exe, output):
    if not msi.AMD64 or exe.name.lower() != "arcdockwin.exe" or not exe.is_file():
        raise ValueError("Expected an x64 build environment and arcdockwin.exe")
    repo = Path(__file__).resolve().parent.parent
    with (repo / "Cargo.toml").open("rb") as manifest:
        if tomllib.load(manifest)["package"]["version"] != VERSION:
            raise ValueError("Confira a versão e o código de produto do MSI antes de empacotar.")
    if output.exists():
        raise FileExistsError(output)
    studio = repo / "target" / "studio"
    apps = [("library", "Biblioteca"), ("study", "Modo Foco"), ("widgets", "Widgets")]
    subprocess.run([str(studio / "Studio.exe"), "--write-icons"], check=True,
                   creationflags=subprocess.CREATE_NO_WINDOW, timeout=15)
    db = msi.init_database(str(output), schema, "WindowsOS " + VERSION, PRODUCT, VERSION, "WindowsOS")
    info = db.GetSummaryInformation(20)
    info.SetProperty(msi.PID_WORDCOUNT, 10)  # compressed, per-user installation
    info.Persist()
    msi.add_data(db, "Property", [("UpgradeCode", UPGRADE), ("ARPNOMODIFY", "1"),
                                   ("SecureCustomProperties", "OLDERPRODUCTS;NEWERPRODUCT")])
    msi.add_data(db, "Upgrade", [(UPGRADE, None, VERSION, None, 0, None, "OLDERPRODUCTS"),
                                 (UPGRADE, VERSION, None, None, 2, None, "NEWERPRODUCT")])
    msi.add_data(db, "LaunchCondition", [
        ("VersionNT64", "O WindowsOS requer Windows de 64 bits."),
        ("Installed OR NOT NEWERPRODUCT", "Uma versão mais recente já está instalada."),
    ])
    cab = msi.CAB("dock.cab")
    feature = msi.Feature(db, "Dock", "WindowsOS", None, 1)
    root = msi.Directory(db, cab, None, str(exe.parent), "TARGETDIR", "SourceDir")
    local = msi.Directory(db, cab, root, "", "LocalAppDataFolder", ".")
    programs = msi.Directory(db, cab, local, "", "UserPrograms", "Programs")
    install = msi.Directory(db, cab, programs, "", "INSTALLDIR", "WindowsOS")
    msi.Directory(db, cab, root, "", "ProgramMenuFolder", ".")
    install.start_component("DockFiles", feature, 0, exe.name, COMPONENT)
    file_id = install.add_file(exe.name, version=VERSION + ".0")
    install.add_file("LICENSE.txt", src=str(repo / "LICENSE"))
    msi.add_data(db, "Shortcut", [("DockShortcut", "ProgramMenuFolder", "WindowsOS", "DockFiles",
                                   "[#" + file_id + "]", None, "WindowsOS", None, None, None, 1, "INSTALLDIR")])
    msi.add_data(db, "Icon", [(key + ".ico", msi.Binary(str(studio / (key + ".ico"))))
                               for key, _ in apps])
    msi.add_data(db, "Shortcut", [
        (key + "Shortcut", "ProgramMenuFolder", "WOS" + str(i) + "|WindowsOS - " + label,
         "DockFiles", "[#" + file_id + "]", "--app " + key, label, None, key + ".ico", 0, 1, "INSTALLDIR")
        for i, (key, label) in enumerate(apps)
    ])
    # Only standard Windows Installer actions. The application owns its roaming profile.
    actions = {"FindRelatedProducts", "LaunchConditions", "CostInitialize", "FileCost", "CostFinalize",
               "InstallValidate", "InstallInitialize", "ProcessComponents", "UnpublishFeatures",
               "RemoveShortcuts", "RemoveFiles", "InstallFiles", "CreateShortcuts", "RegisterUser",
               "RegisterProduct", "PublishFeatures", "PublishProduct", "InstallFinalize", "UnregisterProduct", "UnpublishProduct"}
    msi.add_data(db, "InstallExecuteSequence",
                 [(name, cond, 50 if name == "FindRelatedProducts" else order)
                  for name, cond, order in sequence.InstallExecuteSequence if name in actions]
                 + [("RemoveExistingProducts", "OLDERPRODUCTS", 1510)])
    msi.add_data(db, "AdminExecuteSequence", sequence.AdminExecuteSequence)
    msi.add_data(db, "AdminUISequence", [r for r in sequence.AdminUISequence if r[2] > 0])
    msi.add_data(db, "InstallUISequence", [r for r in sequence.InstallUISequence
                 if r[0] in {"FindRelatedProducts", "CostInitialize", "FileCost", "CostFinalize", "ExecuteAction"}]
                 + [("Welcome", "NOT Installed", 1100)])
    welcome = msi.Dialog(db, "Welcome", 50, 50, 305, 115, 3, "WindowsOS " + VERSION, "Install", "Install", "Cancel")
    welcome.text("Info", 14, 12, 275, 55, 3, "Instalar WindowsOS para este usuario. Feche a versao anterior antes de abrir o WindowsOS pelo menu Iniciar.")
    welcome.pushbutton("Install", 158, 82, 64, 18, 3, "Instalar", "Cancel").event("EndDialog", "Return")
    welcome.pushbutton("Cancel", 228, 82, 63, 18, 3, "Cancelar", "Install").event("EndDialog", "Exit")
    cab.commit(db)
    db.Commit()


if __name__ == "__main__":
    build(Path(sys.argv[1]).resolve(), Path(sys.argv[2]).resolve())

