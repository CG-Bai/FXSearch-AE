/*
 * FXSearch - In-Process ExtendScript Engine (ES3 Compatible for AE CC - AE 2027+)
 * Executed directly via AEGP_UtilitySuite6->AEGP_ExecuteScript.
 */
var __FXSearchEngine = (function () {
    function pad4(hex) {
        while (hex.length < 4) {
            hex = "0" + hex;
        }
        return hex;
    }

    function escapeJsonString(str) {
        var s = String(str);
        var out = ['"'];
        for (var i = 0; i < s.length; i++) {
            var ch = s.charAt(i);
            var code = s.charCodeAt(i);
            if (ch === '"') {
                out.push('\\"');
            } else if (ch === "\\") {
                out.push("\\\\");
            } else if (ch === "\b") {
                out.push("\\b");
            } else if (ch === "\f") {
                out.push("\\f");
            } else if (ch === "\n") {
                out.push("\\n");
            } else if (ch === "\r") {
                out.push("\\r");
            } else if (ch === "\t") {
                out.push("\\t");
            } else if (code < 32 || code > 126) {
                out.push("\\u" + pad4(code.toString(16)));
            } else {
                out.push(ch);
            }
        }
        out.push('"');
        return out.join("");
    }

    function toJson(val) {
        if (val === null || val === undefined) {
            return "null";
        }
        var t = typeof val;
        if (t === "boolean") {
            return val ? "true" : "false";
        }
        if (t === "number") {
            return isFinite(val) ? String(val) : "null";
        }
        if (t === "string") {
            return escapeJsonString(val);
        }
        if (val instanceof Array) {
            var arrParts = [];
            for (var i = 0; i < val.length; i++) {
                arrParts.push(toJson(val[i]));
            }
            return "[" + arrParts.join(",") + "]";
        }
        if (t === "object") {
            var objParts = [];
            for (var k in val) {
                if (val.hasOwnProperty(k) && val[k] !== undefined) {
                    objParts.push(escapeJsonString(k) + ":" + toJson(val[k]));
                }
            }
            return "{" + objParts.join(",") + "}";
        }
        return "null";
    }

    function getActiveComp() {
        if (!app.project) {
            return null;
        }
        var item = app.project.activeItem;
        if (item && item instanceof CompItem) {
            return item;
        }
        return null;
    }

    function createAdjustmentLayerInComp(comp) {
        var adj = comp.layers.addSolid(
            [1.0, 1.0, 1.0],
            "Adjustment Layer",
            comp.width,
            comp.height,
            comp.pixelAspect,
            comp.duration
        );
        adj.adjustmentLayer = true;
        adj.label = 5;
        return adj;
    }

    function getContext() {
        var comp = getActiveComp();
        return {
            ok: true,
            aeVersion: app.version || "",
            hasProject: Boolean(app.project),
            activeCompId: comp ? comp.id : 0,
            activeCompName: comp ? comp.name : "",
            selectedLayerCount: comp ? comp.selectedLayers.length : 0
        };
    }

    function getInstalledEffects() {
        var list = [];
        var effects = app.effects;
        if (effects) {
            for (var i = 0; i < effects.length; i++) {
                var fx = effects[i];
                var dName = fx.displayName || "";
                var mName = fx.matchName || "";
                var cat = fx.category || "";
                if (!dName || !mName || cat === "_Obsolete") {
                    continue;
                }
                list.push({
                    displayName: dName,
                    matchName: mName,
                    category: cat || "Other",
                    version: fx.version || ""
                });
            }
        }
        return {
            ok: true,
            aeVersion: app.version || "",
            effects: list
        };
    }

    function applyEffect(payload) {
        var comp = getActiveComp();
        if (!comp) {
            return {
                ok: false,
                error: "请先在 After Effects 中打开并激活一个合成"
            };
        }

        var matchName = payload.matchName || "";
        var displayName = payload.displayName || matchName;
        var forceAdj = Boolean(payload.forceAdjustmentLayer);

        if (!matchName) {
            return { ok: false, error: "缺少效果 matchName" };
        }

        var appliedCount = 0;
        app.beginUndoGroup("FXSearch: " + displayName);
        try {
            var targets = [];
            if (forceAdj || comp.selectedLayers.length === 0) {
                targets.push(createAdjustmentLayerInComp(comp));
            } else {
                for (var i = 0; i < comp.selectedLayers.length; i++) {
                    targets.push(comp.selectedLayers[i]);
                }
            }

            var selProps = comp.selectedProperties;
            for (var p = selProps.length - 1; p >= 0; p--) {
                try {
                    selProps[p].selected = false;
                } catch (e1) {}
            }

            for (var t = 0; t < targets.length; t++) {
                var layer = targets[t];
                var parade = layer.property("ADBE Effect Parade");
                if (parade && parade.canAddProperty(matchName)) {
                    var added = parade.addProperty(matchName);
                    if (added) {
                        try {
                            added.selected = true;
                        } catch (e2) {}
                        appliedCount++;
                    }
                }
            }
        } catch (err) {
            return { ok: false, error: "应用效果失败: " + String(err.message || err) };
        } finally {
            app.endUndoGroup();
        }

        if (appliedCount === 0) {
            return { ok: false, error: "当前选中图层不支持添加该效果（如摄像机或灯光层）" };
        }
        return { ok: true, appliedCount: appliedCount };
    }

    function applyPreset(payload) {
        var comp = getActiveComp();
        if (!comp) {
            return { ok: false, error: "请先在 After Effects 中打开并激活一个合成" };
        }

        var filePath = payload.filePath || "";
        var presetName = payload.presetName || "Preset";
        var forceAdj = Boolean(payload.forceAdjustmentLayer);
        var presetFile = new File(filePath);
        if (!presetFile.exists) {
            return { ok: false, error: "找不到预设文件: " + filePath };
        }

        var appliedCount = 0;
        app.beginUndoGroup("FXSearch Preset: " + presetName);
        try {
            var targets = [];
            if (forceAdj || comp.selectedLayers.length === 0) {
                targets.push(createAdjustmentLayerInComp(comp));
            } else {
                for (var i = 0; i < comp.selectedLayers.length; i++) {
                    targets.push(comp.selectedLayers[i]);
                }
            }

            for (var s = comp.selectedLayers.length - 1; s >= 0; s--) {
                comp.selectedLayers[s].selected = false;
            }

            for (var t = 0; t < targets.length; t++) {
                var target = targets[t];
                for (var c = comp.selectedLayers.length - 1; c >= 0; c--) {
                    comp.selectedLayers[c].selected = false;
                }
                target.selected = true;
                target.applyPreset(presetFile);
                appliedCount++;
            }

            for (var r = 0; r < targets.length; r++) {
                targets[r].selected = true;
            }
        } catch (err) {
            return { ok: false, error: "应用预设失败: " + String(err.message || err) };
        } finally {
            app.endUndoGroup();
        }

        return { ok: true, appliedCount: appliedCount };
    }

    function scanUsedEffects() {
        if (!app.project) {
            return { ok: true, activeCompId: 0, activeCompName: "", items: [] };
        }

        var activeComp = getActiveComp();
        var activeCompId = activeComp ? activeComp.id : 0;
        var activeCompName = activeComp ? activeComp.name : "";

        var items = app.project.items;
        var totalItems = items.length;
        var results = [];

        for (var c = 1; c <= totalItems; c++) {
            var projItem = items[c];
            if (!(projItem instanceof CompItem)) {
                continue;
            }
            var isAct = projItem.id === activeCompId;
            var numLayers = projItem.numLayers;

            for (var l = 1; l <= numLayers; l++) {
                var layer = projItem.layer(l);
                if (layer instanceof CameraLayer || layer instanceof LightLayer) {
                    continue;
                }
                var parade = layer.property("ADBE Effect Parade");
                if (!parade || parade.numProperties === 0) {
                    continue;
                }
                var numFx = parade.numProperties;
                for (var e = 1; e <= numFx; e++) {
                    var fx = parade.property(e);
                    if (!fx) {
                        continue;
                    }
                    var fxEnabled = true;
                    try {
                        if (fx.canSetEnabled) {
                            fxEnabled = fx.enabled;
                        }
                    } catch (errEn) {}

                    results.push({
                        compId: projItem.id,
                        compName: projItem.name,
                        isActiveComp: isAct,
                        layerIndex: l,
                        layerName: layer.name,
                        layerLabel: layer.label || 0,
                        effectIndex: e,
                        effectName: fx.name || "",
                        matchName: fx.matchName || "",
                        effectEnabled: fxEnabled
                    });
                }
            }
        }

        return {
            ok: true,
            activeCompId: activeCompId,
            activeCompName: activeCompName,
            items: results
        };
    }

    function findCompByIdOrName(compId, compName) {
        if (!app.project) {
            return null;
        }
        if (compId) {
            var byId = app.project.itemByID(Number(compId));
            if (byId && byId instanceof CompItem) {
                return byId;
            }
        }
        if (compName) {
            for (var i = 1; i <= app.project.numItems; i++) {
                var it = app.project.items[i];
                if (it instanceof CompItem && it.name === compName) {
                    return it;
                }
            }
        }
        return null;
    }

    function revealUsedEffect(payload) {
        var comp = findCompByIdOrName(payload.compId, payload.compName);
        if (!comp) {
            return { ok: false, error: "未找到目标合成" };
        }

        var subAction = payload.subAction || "reveal";
        var layerIdx = Number(payload.layerIndex) || 1;
        var effectIdx = Number(payload.effectIndex) || 1;
        var matchName = payload.matchName || "";
        var effectName = payload.effectName || "";

        if (layerIdx < 1 || layerIdx > comp.numLayers) {
            return { ok: false, error: "目标图层索引超出范围" };
        }

        var targetLayer = comp.layer(layerIdx);
        var parade = targetLayer.property("ADBE Effect Parade");
        var targetFx = null;

        if (parade && parade.numProperties > 0) {
            if (effectIdx >= 1 && effectIdx <= parade.numProperties) {
                var candidate = parade.property(effectIdx);
                if (candidate && (!matchName || candidate.matchName === matchName)) {
                    targetFx = candidate;
                }
            }
            if (!targetFx) {
                for (var i = 1; i <= parade.numProperties; i++) {
                    var prop = parade.property(i);
                    if (
                        prop &&
                        ((matchName && prop.matchName === matchName) ||
                            (effectName && prop.name === effectName))
                    ) {
                        targetFx = prop;
                        break;
                    }
                }
            }
        }

        if (subAction === "toggle") {
            if (!targetFx || !targetFx.canSetEnabled) {
                return { ok: false, error: "该效果不支持启用/禁用切换" };
            }
            var newState = !targetFx.enabled;
            app.beginUndoGroup("FXSearch: Toggle " + targetFx.name);
            try {
                targetFx.enabled = newState;
            } finally {
                app.endUndoGroup();
            }
            return { ok: true, toggled: true, effectEnabled: newState };
        }

        app.beginUndoGroup("FXSearch: Locate Effect");
        try {
            var viewer = comp.openInViewer();
            if (viewer) {
                try {
                    viewer.setActive();
                } catch (eViewer) {}
            }

            if (targetLayer.shy && comp.hideShyLayers) {
                comp.hideShyLayers = false;
            }
            if (targetLayer.locked) {
                targetLayer.locked = false;
            }

            for (var s = comp.selectedLayers.length - 1; s >= 0; s--) {
                try {
                    comp.selectedLayers[s].selected = false;
                } catch (eSelL) {}
            }
            var selProps = comp.selectedProperties;
            for (var p = selProps.length - 1; p >= 0; p--) {
                try {
                    selProps[p].selected = false;
                } catch (eSelP) {}
            }

            targetLayer.selected = true;
            if (targetFx) {
                try {
                    targetFx.selected = true;
                } catch (eFxSel) {}
            }

            try {
                app.executeCommand(2771);
            } catch (eCmd1) {}

            try {
                if (targetFx) {
                    targetFx.selected = true;
                }
            } catch (eReSel) {}

            try {
                app.executeCommand(3734);
            } catch (eCmd2) {}
        } catch (err) {
            return { ok: false, error: "定位图层效果失败: " + String(err.message || err) };
        } finally {
            app.endUndoGroup();
        }

        return { ok: true };
    }

    function normalizeParamKey(name) {
        if (!name) return "";
        var s = String(name).toLowerCase();
        if (s === "blurriness" || s === "blur radius") return "__blur_amount";
        if (s === "\u6a21\u7cca\u5ea6" || s === "\u6a21\u7cca\u534a\u5f84") return "__blur_amount";
        return s;
    }

    function snapshotEffectParams(fx) {
        var map = {};
        try {
            var n = fx.numProperties;
            for (var i = 1; i <= n; i++) {
                try {
                    var p = fx.property(i);
                    if (!p || p.propertyType !== PropertyType.PROPERTY) continue;
                    var pvt = p.propertyValueType;
                    if (
                        pvt !== PropertyValueType.OneD &&
                        pvt !== PropertyValueType.TwoD &&
                        pvt !== PropertyValueType.TwoD_SPATIAL &&
                        pvt !== PropertyValueType.ThreeD &&
                        pvt !== PropertyValueType.ThreeD_SPATIAL &&
                        pvt !== PropertyValueType.COLOR
                    ) {
                        continue;
                    }
                    if (!p.isTimeVarying) {
                        var k = normalizeParamKey(p.name);
                        if (k) {
                            map[k] = { value: p.value, pvt: pvt };
                        }
                    }
                } catch (eP) {}
            }
        } catch (eAll) {}
        return map;
    }

    function restoreCompatibleParams(addedFx, snap) {
        if (!addedFx || !snap) return;
        try {
            var n = addedFx.numProperties;
            for (var i = 1; i <= n; i++) {
                try {
                    var p = addedFx.property(i);
                    if (!p || p.propertyType !== PropertyType.PROPERTY || !p.canSetValue) continue;
                    var k = normalizeParamKey(p.name);
                    if (!k || !snap.hasOwnProperty(k)) continue;
                    var entry = snap[k];
                    if (entry && entry.pvt === p.propertyValueType) {
                        p.setValue(entry.value);
                    }
                } catch (eSet) {}
            }
        } catch (eAll) {}
    }

    function findEffectOnParade(parade, fxIdx, matchName, effectName) {
        if (!parade || parade.numProperties === 0) return null;
        if (fxIdx >= 1 && fxIdx <= parade.numProperties) {
            var cand = parade.property(fxIdx);
            if (cand && (!matchName || cand.matchName === matchName)) {
                return cand;
            }
        }
        for (var k = 1; k <= parade.numProperties; k++) {
            var pr = parade.property(k);
            if (
                pr &&
                ((matchName && pr.matchName === matchName) ||
                    (effectName && pr.name === effectName))
            ) {
                return pr;
            }
        }
        return null;
    }

    function deselectComp(comp) {
        try {
            var sp = comp.selectedProperties;
            for (var p = sp.length - 1; p >= 0; p--) {
                try { sp[p].selected = false; } catch (e1) {}
            }
        } catch (e2) {}
        try {
            var sl = comp.selectedLayers;
            for (var l = sl.length - 1; l >= 0; l--) {
                try { sl[l].selected = false; } catch (e3) {}
            }
        } catch (e4) {}
    }

    function deepSnapshotPropertyGroup(group) {
        var entries = [];
        try {
            var n = group.numProperties;
            for (var i = 1; i <= n; i++) {
                try {
                    var p = group.property(i);
                    if (!p) continue;
                    if (p.propertyType === PropertyType.PROPERTY) {
                        var pvt = p.propertyValueType;
                        var isSupportedVal =
                            pvt === PropertyValueType.OneD ||
                            pvt === PropertyValueType.TwoD ||
                            pvt === PropertyValueType.TwoD_SPATIAL ||
                            pvt === PropertyValueType.ThreeD ||
                            pvt === PropertyValueType.ThreeD_SPATIAL ||
                            pvt === PropertyValueType.COLOR;
                        var rec = {
                            index: i,
                            matchName: p.matchName || "",
                            isGroup: false,
                            hasVal: false,
                            value: null,
                            keys: [],
                            exprEnabled: false,
                            expr: ""
                        };
                        if (isSupportedVal) {
                            if (p.numKeys > 0) {
                                for (var k = 1; k <= p.numKeys; k++) {
                                    var kd = {
                                        time: p.keyTime(k),
                                        value: p.keyValue(k),
                                        inType: p.keyInInterpolationType(k),
                                        outType: p.keyOutInterpolationType(k),
                                        inEase: null,
                                        outEase: null,
                                        inSp: null,
                                        outSp: null,
                                        roving: false
                                    };
                                    try {
                                        kd.inEase = p.keyInTemporalEase(k);
                                        kd.outEase = p.keyOutTemporalEase(k);
                                    } catch (eEase) {}
                                    if (
                                        pvt === PropertyValueType.TwoD_SPATIAL ||
                                        pvt === PropertyValueType.ThreeD_SPATIAL
                                    ) {
                                        try {
                                            kd.inSp = p.keyInSpatialTangent(k);
                                            kd.outSp = p.keyOutSpatialTangent(k);
                                            kd.roving = p.keyRoving(k);
                                        } catch (eSp) {}
                                    }
                                    rec.keys.push(kd);
                                }
                            } else {
                                rec.hasVal = true;
                                rec.value = p.value;
                            }
                        }
                        try {
                            if (p.canSetExpression && p.expression) {
                                rec.expr = p.expression;
                                rec.exprEnabled = Boolean(p.expressionEnabled);
                            }
                        } catch (eEx) {}
                        entries.push(rec);
                    } else if (
                        p.propertyType === PropertyType.INDEXED_GROUP ||
                        p.propertyType === PropertyType.NAMED_GROUP
                    ) {
                        entries.push({
                            index: i,
                            matchName: p.matchName || "",
                            isGroup: true,
                            children: deepSnapshotPropertyGroup(p)
                        });
                    }
                } catch (eItem) {}
            }
        } catch (eGrp) {}
        return entries;
    }

    function deepRestorePropertyGroup(group, entries) {
        if (!group || !entries) return;
        for (var i = 0; i < entries.length; i++) {
            var rec = entries[i];
            try {
                var p = null;
                if (rec.index >= 1 && rec.index <= group.numProperties) {
                    var cand = group.property(rec.index);
                    if (cand && (!rec.matchName || cand.matchName === rec.matchName)) {
                        p = cand;
                    }
                }
                if (!p && rec.matchName) {
                    p = group.property(rec.matchName);
                }
                if (!p) continue;
                if (rec.isGroup) {
                    deepRestorePropertyGroup(p, rec.children);
                } else {
                    if (rec.keys && rec.keys.length > 0 && p.canVaryOverTime) {
                        for (var k = 0; k < rec.keys.length; k++) {
                            var kd = rec.keys[k];
                            try {
                                p.setValueAtTime(kd.time, kd.value);
                            } catch (eKv) {}
                        }
                        for (var k2 = 0; k2 < rec.keys.length; k2++) {
                            var kd2 = rec.keys[k2];
                            var ki = k2 + 1;
                            try {
                                p.setInterpolationTypeAtKey(ki, kd2.inType, kd2.outType);
                            } catch (eIt) {}
                            try {
                                if (kd2.inEase && kd2.outEase) {
                                    p.setTemporalEaseAtKey(ki, kd2.inEase, kd2.outEase);
                                }
                            } catch (eTe) {}
                            try {
                                if (kd2.inSp && kd2.outSp) {
                                    p.setSpatialTangentsAtKey(ki, kd2.inSp, kd2.outSp);
                                }
                                if (kd2.roving) {
                                    p.setRovingAtKey(ki, true);
                                }
                            } catch (eSp2) {}
                        }
                    } else if (rec.hasVal && p.canSetValue) {
                        try {
                            p.setValue(rec.value);
                        } catch (eSv) {}
                    }
                    if (rec.expr && p.canSetExpression) {
                        try {
                            p.expression = rec.expr;
                            p.expressionEnabled = rec.exprEnabled;
                        } catch (eEx2) {}
                    }
                }
            } catch (eOne) {}
        }
    }

    function replaceUsedEffects(payload) {
        if (!app.project) {
            return { ok: false, error: "\u8bf7\u5148\u5728 After Effects \u4e2d\u6253\u5f00\u4e00\u4e2a\u5de5\u7a0b" };
        }
        var replaceKind = payload.replaceKind || "effect";
        var newMatchName = payload.newMatchName || "";
        var newDisplayName = payload.newDisplayName || newMatchName || "Preset";
        var presetFilePath = payload.presetFilePath || "";
        var sourceEffect = payload.sourceEffect || null;
        var targets = payload.targets || [];

        if (!(targets instanceof Array) || targets.length === 0) {
            return { ok: false, error: "\u8bf7\u5148\u9009\u62e9\u8981\u66ff\u6362\u7684\u5df2\u7528\u6548\u679c" };
        }

        var presetFile = null;
        if (replaceKind === "preset") {
            presetFile = new File(presetFilePath);
            if (!presetFile.exists) {
                return { ok: false, error: "\u627e\u4e0d\u5230\u9884\u8bbe\u6587\u4ef6: " + presetFilePath };
            }
        } else if (replaceKind === "effect") {
            if (!newMatchName) {
                return { ok: false, error: "\u7f3a\u5c11\u76ee\u6807\u6548\u679c matchName" };
            }
        } else if (replaceKind === "existingEffect") {
            if (!sourceEffect) {
                return { ok: false, error: "\u7f3a\u5c11\u6e90\u6548\u679c\u4fe1\u606f" };
            }
        } else {
            return { ok: false, error: "\u4e0d\u652f\u6301\u7684\u66ff\u6362\u6a21\u5f0f: " + replaceKind };
        }

        // Copy and sort by compId, layerIndex, effectIndex DESC so same-layer replacements never shift indices
        var sorted = [];
        for (var i = 0; i < targets.length; i++) {
            sorted.push(targets[i]);
        }
        sorted.sort(function (a, b) {
            var ca = Number(a.compId) || 0;
            var cb = Number(b.compId) || 0;
            if (ca !== cb) return ca - cb;
            var la = Number(a.layerIndex) || 0;
            var lb = Number(b.layerIndex) || 0;
            if (la !== lb) return la - lb;
            return (Number(b.effectIndex) || 0) - (Number(a.effectIndex) || 0);
        });

        var origActiveComp = getActiveComp();
        var replacedCount = 0;
        var failedCount = 0;
        var lastError = "";

        // Prepare source effect snapshot & native clipboard copy if replacing from an existing tuned effect
        var srcMatchName = "";
        var srcCustomName = "";
        var srcDeepSnap = null;
        var srcCopiedNative = false;
        var srcCompId = 0;
        var srcLayerIdx = 0;
        var srcEffectIdx = 0;

        if (replaceKind === "existingEffect") {
            var srcComp = findCompByIdOrName(sourceEffect.compId, sourceEffect.compName);
            if (!srcComp) {
                return { ok: false, error: "\u672a\u627e\u5230\u6e90\u6548\u679c\u6240\u5728\u5408\u6210" };
            }
            srcCompId = srcComp.id;
            srcLayerIdx = Number(sourceEffect.layerIndex) || 0;
            if (srcLayerIdx < 1 || srcLayerIdx > srcComp.numLayers) {
                return { ok: false, error: "\u6e90\u6548\u679c\u56fe\u5c42\u7d22\u5f15\u8d85\u51fa\u8303\u56f4" };
            }
            var srcLayer = srcComp.layer(srcLayerIdx);
            var srcParade = srcLayer.property("ADBE Effect Parade");
            var srcFx = findEffectOnParade(
                srcParade,
                Number(sourceEffect.effectIndex) || 0,
                sourceEffect.matchName || "",
                sourceEffect.effectName || ""
            );
            if (!srcFx) {
                return { ok: false, error: "\u672a\u627e\u5230\u6e90\u6548\u679c" };
            }
            srcEffectIdx = srcFx.propertyIndex;
            srcMatchName = srcFx.matchName || "";
            srcCustomName = srcFx.name || "";
            newDisplayName = srcCustomName || newDisplayName;
            srcDeepSnap = deepSnapshotPropertyGroup(srcFx);

            // Attempt native Edit -> Copy (ID 19) to capture 100% of custom UI data (Curves, Optical Flares, etc.)
            var srcWasLocked = false;
            try {
                srcWasLocked = Boolean(srcLayer.locked);
                if (srcWasLocked) srcLayer.locked = false;
                var sv = srcComp.openInViewer();
                if (sv) {
                    try { sv.setActive(); } catch (eSv) {}
                }
                deselectComp(srcComp);
                srcLayer.selected = true;
                srcFx.selected = true;
                app.executeCommand(19);
                srcCopiedNative = true;
            } catch (eCopy) {
                srcCopiedNative = false;
            } finally {
                try {
                    if (srcWasLocked) srcLayer.locked = true;
                } catch (eSL) {}
            }
        }

        app.beginUndoGroup("FXSearch: Replace -> " + newDisplayName);
        var lastOpenedCompId = 0;
        try {
            for (var t = 0; t < sorted.length; t++) {
                var item = sorted[t];
                var comp = findCompByIdOrName(item.compId, item.compName);
                if (!comp) {
                    failedCount++;
                    lastError = "\u672a\u627e\u5230\u76ee\u6807\u5408\u6210";
                    continue;
                }
                var layerIdx = Number(item.layerIndex) || 0;
                if (layerIdx < 1 || layerIdx > comp.numLayers) {
                    failedCount++;
                    lastError = "\u76ee\u6807\u56fe\u5c42\u7d22\u5f15\u8d85\u51fa\u8303\u56f4";
                    continue;
                }

                var layer = comp.layer(layerIdx);
                var wasLocked = false;
                var savedSelLayers = [];
                try {
                    wasLocked = Boolean(layer.locked);
                    if (wasLocked) {
                        layer.locked = false;
                    }
                    var parade = layer.property("ADBE Effect Parade");
                    if (!parade) {
                        failedCount++;
                        lastError = "\u76ee\u6807\u56fe\u5c42\u4e0d\u652f\u6301\u6548\u679c";
                        continue;
                    }

                    var oldFx = findEffectOnParade(
                        parade,
                        Number(item.effectIndex) || 0,
                        item.matchName || "",
                        item.effectName || ""
                    );
                    if (!oldFx) {
                        failedCount++;
                        lastError = "\u672a\u627e\u5230\u539f\u6548\u679c";
                        continue;
                    }

                    // Skip replacing the exact source effect with itself
                    if (
                        replaceKind === "existingEffect" &&
                        comp.id === srcCompId &&
                        layerIdx === srcLayerIdx &&
                        oldFx.propertyIndex === srcEffectIdx
                    ) {
                        continue;
                    }

                    var oldSlot = oldFx.propertyIndex;
                    var oldMatchExact = oldFx.matchName || item.matchName || "";
                    var oldNameExact = oldFx.name || item.effectName || "";
                    var oldEnabled = true;
                    try {
                        if (oldFx.canSetEnabled) {
                            oldEnabled = oldFx.enabled;
                        }
                    } catch (eEn) {}

                    if (replaceKind === "effect") {
                        if (!parade.canAddProperty(newMatchName)) {
                            failedCount++;
                            lastError = "\u76ee\u6807\u56fe\u5c42\u4e0d\u652f\u6301\u6dfb\u52a0\u65b0\u6548\u679c: " + newDisplayName;
                            continue;
                        }
                        var paramSnap = snapshotEffectParams(oldFx);
                        oldFx.remove();

                        var added = parade.addProperty(newMatchName);
                        if (added) {
                            try {
                                if (oldSlot >= 1 && oldSlot <= parade.numProperties) {
                                    added.moveTo(oldSlot);
                                }
                            } catch (eMv) {}
                            var finalFx = added;
                            try {
                                if (oldSlot >= 1 && oldSlot <= parade.numProperties) {
                                    finalFx = parade.property(oldSlot);
                                }
                            } catch (eRef) {}
                            try {
                                if (finalFx && finalFx.canSetEnabled) {
                                    finalFx.enabled = oldEnabled;
                                }
                            } catch (eSetEn) {}
                            restoreCompatibleParams(finalFx, paramSnap);
                            replacedCount++;
                        } else {
                            failedCount++;
                        }
                    } else if (replaceKind === "preset") {
                        for (var sl = 0; sl < comp.selectedLayers.length; sl++) {
                            savedSelLayers.push(comp.selectedLayers[sl]);
                        }
                        oldFx.remove();
                        var countAfterRemove = parade.numProperties;
                        deselectComp(comp);
                        layer.selected = true;
                        layer.applyPreset(presetFile);

                        var addedCount = parade.numProperties - countAfterRemove;
                        if (addedCount > 0) {
                            for (var aIdx = 0; aIdx < addedCount; aIdx++) {
                                try {
                                    var curPos = countAfterRemove + 1 + aIdx;
                                    var dstPos = oldSlot + aIdx;
                                    if (curPos >= 1 && curPos <= parade.numProperties && dstPos >= 1 && dstPos <= parade.numProperties) {
                                        parade.property(curPos).moveTo(dstPos);
                                    }
                                } catch (eMvP) {}
                            }
                            if (addedCount === 1 && !oldEnabled) {
                                try {
                                    var pFx = parade.property(oldSlot);
                                    if (pFx && pFx.canSetEnabled) pFx.enabled = false;
                                } catch (eEnP) {}
                            }
                        }
                        replacedCount++;
                    } else if (replaceKind === "existingEffect") {
                        if (!parade.canAddProperty(srcMatchName)) {
                            failedCount++;
                            lastError = "\u76ee\u6807\u56fe\u5c42\u4e0d\u652f\u6301\u6dfb\u52a0\u6e90\u6548\u679c: " + newDisplayName;
                            continue;
                        }

                        var pastedOk = false;
                        if (srcCopiedNative) {
                            try {
                                if (lastOpenedCompId !== comp.id) {
                                    var cv = comp.openInViewer();
                                    if (cv) {
                                        try { cv.setActive(); } catch (eCv) {}
                                    }
                                    lastOpenedCompId = comp.id;
                                }
                                var beforePasteCount = parade.numProperties;
                                deselectComp(comp);
                                layer.selected = true;
                                app.executeCommand(20); // Edit -> Paste
                                if (parade.numProperties === beforePasteCount + 1) {
                                    var pastedCand = parade.property(parade.numProperties);
                                    if (pastedCand && pastedCand.matchName === srcMatchName) {
                                        pastedOk = true;
                                    } else if (pastedCand) {
                                        try { pastedCand.remove(); } catch (eRmBad) {}
                                    }
                                }
                            } catch (ePaste) {
                                pastedOk = false;
                            }
                        }

                        if (pastedOk) {
                            // Re-fetch parade & old effect AFTER Paste because AE invalidates prior Property refs!
                            var freshParade = layer.property("ADBE Effect Parade");
                            var newlyPastedEnd = freshParade.numProperties;
                            var oldToRemove = null;
                            if (oldSlot >= 1 && oldSlot < newlyPastedEnd) {
                                var candOld = freshParade.property(oldSlot);
                                if (candOld && (!oldMatchExact || candOld.matchName === oldMatchExact)) {
                                    oldToRemove = candOld;
                                }
                            }
                            if (!oldToRemove) {
                                for (var rIdx = 1; rIdx < newlyPastedEnd; rIdx++) {
                                    var prOld = freshParade.property(rIdx);
                                    if (
                                        prOld &&
                                        ((oldMatchExact && prOld.matchName === oldMatchExact) ||
                                            (oldNameExact && prOld.name === oldNameExact))
                                    ) {
                                        oldToRemove = prOld;
                                        oldSlot = rIdx;
                                        break;
                                    }
                                }
                            }
                            if (oldToRemove) {
                                oldToRemove.remove();
                            }

                            var freshParade2 = layer.property("ADBE Effect Parade");
                            var newEndIdx = freshParade2.numProperties;
                            try {
                                if (newEndIdx >= 1 && oldSlot >= 1 && oldSlot <= newEndIdx && oldSlot !== newEndIdx) {
                                    freshParade2.property(newEndIdx).moveTo(oldSlot);
                                }
                            } catch (eMvC) {}
                            try {
                                var freshParade3 = layer.property("ADBE Effect Parade");
                                var movedFx = freshParade3.property(oldSlot);
                                if (movedFx && movedFx.canSetEnabled && !oldEnabled) {
                                    movedFx.enabled = false;
                                }
                            } catch (eEnC) {}
                            replacedCount++;
                        } else {
                            // Reliable ExtendScript deep-clone fallback (values + keyframes + expressions + name)
                            var freshParadeFb = layer.property("ADBE Effect Parade");
                            var oldFb = findEffectOnParade(freshParadeFb, oldSlot, oldMatchExact, oldNameExact);
                            if (oldFb) {
                                oldSlot = oldFb.propertyIndex;
                                oldFb.remove();
                            }
                            var cloned = freshParadeFb.addProperty(srcMatchName);
                            if (cloned) {
                                try {
                                    if (oldSlot >= 1 && oldSlot <= freshParadeFb.numProperties) {
                                        cloned.moveTo(oldSlot);
                                    }
                                } catch (eMvF) {}
                                var finalClone = cloned;
                                try {
                                    if (oldSlot >= 1 && oldSlot <= freshParadeFb.numProperties) {
                                        finalClone = freshParadeFb.property(oldSlot);
                                    }
                                } catch (eRefF) {}
                                try {
                                    if (finalClone && srcCustomName) {
                                        finalClone.name = srcCustomName;
                                    }
                                } catch (eNm) {}
                                try {
                                    if (finalClone && finalClone.canSetEnabled) {
                                        finalClone.enabled = oldEnabled;
                                    }
                                } catch (eEnF) {}
                                deepRestorePropertyGroup(finalClone, srcDeepSnap);
                                replacedCount++;
                            } else {
                                failedCount++;
                            }
                        }
                    }
                } catch (errLayer) {
                    failedCount++;
                    lastError = String(errLayer.message || errLayer);
                } finally {
                    if (savedSelLayers.length > 0) {
                        try {
                            deselectComp(comp);
                            for (var r = 0; r < savedSelLayers.length; r++) {
                                try { savedSelLayers[r].selected = true; } catch (eRs) {}
                            }
                        } catch (eRsAll) {}
                    }
                    try {
                        if (wasLocked) {
                            layer.locked = true;
                        }
                    } catch (eLock) {}
                }
            }
        } finally {
            app.endUndoGroup();
            if (origActiveComp && lastOpenedCompId !== 0 && origActiveComp.id !== lastOpenedCompId) {
                try {
                    var origV = origActiveComp.openInViewer();
                    if (origV) {
                        try { origV.setActive(); } catch (eOv) {}
                    }
                } catch (eOrig) {}
            }
        }

        if (replacedCount === 0) {
            return {
                ok: false,
                error: lastError || "\u66ff\u6362\u6548\u679c\u5931\u8d25"
            };
        }
        return {
            ok: true,
            replacedCount: replacedCount,
            failedCount: failedCount,
            newDisplayName: newDisplayName
        };
    }

    function deleteUsedEffects(payload) {
        if (!app.project) {
            return { ok: false, error: "\u8bf7\u5148\u5728 After Effects \u4e2d\u6253\u5f00\u4e00\u4e2a\u5de5\u7a0b" };
        }
        var targets = payload.targets || [];
        if (!(targets instanceof Array) || targets.length === 0) {
            return { ok: false, error: "\u8bf7\u5148\u9009\u62e9\u8981\u5220\u9664\u7684\u5df2\u7528\u6548\u679c" };
        }

        // Sort by compId, layerIndex, effectIndex DESC so removing multiple effects on one layer never shifts indices
        var sorted = [];
        for (var i = 0; i < targets.length; i++) {
            sorted.push(targets[i]);
        }
        sorted.sort(function (a, b) {
            var ca = Number(a.compId) || 0;
            var cb = Number(b.compId) || 0;
            if (ca !== cb) return ca - cb;
            var la = Number(a.layerIndex) || 0;
            var lb = Number(b.layerIndex) || 0;
            if (la !== lb) return la - lb;
            return (Number(b.effectIndex) || 0) - (Number(a.effectIndex) || 0);
        });

        var deletedCount = 0;
        var failedCount = 0;
        var lastError = "";

        app.beginUndoGroup("FXSearch: Delete Used Effects");
        try {
            for (var t = 0; t < sorted.length; t++) {
                var item = sorted[t];
                var comp = findCompByIdOrName(item.compId, item.compName);
                if (!comp) {
                    failedCount++;
                    lastError = "\u672a\u627e\u5230\u76ee\u6807\u5408\u6210";
                    continue;
                }
                var layerIdx = Number(item.layerIndex) || 0;
                if (layerIdx < 1 || layerIdx > comp.numLayers) {
                    failedCount++;
                    lastError = "\u76ee\u6807\u56fe\u5c42\u7d22\u5f15\u8d85\u51fa\u8303\u56f4";
                    continue;
                }

                var layer = comp.layer(layerIdx);
                var wasLocked = false;
                try {
                    wasLocked = Boolean(layer.locked);
                    if (wasLocked) {
                        layer.locked = false;
                    }
                    var parade = layer.property("ADBE Effect Parade");
                    var fx = findEffectOnParade(
                        parade,
                        Number(item.effectIndex) || 0,
                        item.matchName || "",
                        item.effectName || ""
                    );
                    if (!fx) {
                        failedCount++;
                        lastError = "\u672a\u627e\u5230\u8981\u5220\u9664\u7684\u6548\u679c";
                        continue;
                    }
                    fx.remove();
                    deletedCount++;
                } catch (errDel) {
                    failedCount++;
                    lastError = String(errDel.message || errDel);
                } finally {
                    try {
                        if (wasLocked) {
                            layer.locked = true;
                        }
                    } catch (eLock) {}
                }
            }
        } finally {
            app.endUndoGroup();
        }

        if (deletedCount === 0) {
            return {
                ok: false,
                error: lastError || "\u5220\u9664\u6548\u679c\u5931\u8d25"
            };
        }
        return {
            ok: true,
            deletedCount: deletedCount,
            failedCount: failedCount
        };
    }

    function dispatch(req) {
        try {
            var action = req.action || "getContext";
            var payload = req.payload || {};
            var res;
            if (action === "getContext") res = getContext();
            else if (action === "getInstalledEffects") res = getInstalledEffects();
            else if (action === "applyEffect") res = applyEffect(payload);
            else if (action === "applyPreset") res = applyPreset(payload);
            else if (action === "scanUsedEffects") res = scanUsedEffects();
            else if (action === "revealUsedEffect") res = revealUsedEffect(payload);
            else if (action === "replaceUsedEffects") res = replaceUsedEffects(payload);
            else if (action === "deleteUsedEffects") res = deleteUsedEffects(payload);
            else res = { ok: false, error: "Unknown action: " + action };
            return toJson(res);
        } catch (e) {
            return toJson({ ok: false, error: String(e.message || e) });
        }
    }

    return { dispatch: dispatch };
})();
