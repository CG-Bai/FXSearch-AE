/*
 * FXSearch.jsx - Headless Window Menu Launcher for FXSearch (by FXLab)
 * Installed in: <After Effects>\Support Files\Scripts\ScriptUI Panels\FXSearch.jsx
 * Clicking Window -> FXSearch.jsx immediately invokes native FXSearch without leaving a script panel open.
 */
(function (thisObj) {
    function triggerFXSearch() {
        // 1. Primary path: invoke registered AEGP menu command (0ms, no file-write permission required)
        try {
            var cmdId = app.findMenuCommandId("FXSearch");
            if (cmdId && cmdId !== 0) {
                app.executeCommand(cmdId);
                return true;
            }
        } catch (e1) {}

        // 2. Fallback path: trigger native FXSearch.aex via temp IPC signal
        try {
            var f = new File(Folder.temp.fsName + "/fxsearch_ipc_trigger.txt");
            f.encoding = "UTF-8";
            if (f.open("w")) {
                f.write("open_fx");
                f.close();
                return true;
            }
        } catch (e2) {}

        return false;
    }

    var now = (new Date()).getTime();
    if ($.global.__fxSearchPanelGuard && (now - $.global.__fxSearchPanelGuard) < 400) {
        return;
    }

    if (thisObj instanceof Panel) {
        // Prevent an empty panel from flashing large before AE closes it
        try {
            thisObj.preferredSize = [1, 1];
            thisObj.margins = 0;
            thisObj.spacing = 0;
        } catch (eSz) {}

        $.global.__fxSearchTriggerOnly = triggerFXSearch;
        $.global.__fxSearchClosePanelAndOpen = function () {
            $.global.__fxSearchPanelGuard = (new Date()).getTime();
            try {
                var selfCmd = app.findMenuCommandId("FXSearch.jsx");
                if (selfCmd && selfCmd !== 0) {
                    app.executeCommand(selfCmd);
                }
            } catch (eClose) {}

            // Open FXSearch right after AE finishes closing the empty ScriptUI panel so focus stays intact
            try {
                app.scheduleTask(
                    "if ($.global.__fxSearchTriggerOnly) $.global.__fxSearchTriggerOnly();",
                    30,
                    false
                );
            } catch (eSched2) {
                triggerFXSearch();
            }
        };

        try {
            app.scheduleTask(
                "if ($.global.__fxSearchClosePanelAndOpen) $.global.__fxSearchClosePanelAndOpen();",
                15,
                false
            );
        } catch (eSched1) {
            triggerFXSearch();
        }
    } else {
        // Run directly via File -> Scripts -> Run Script File...
        triggerFXSearch();
    }
})(this);
