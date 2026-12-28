// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

// Reads a classic dialog through MSAA. UI Automation sees nothing in Office's
// older dialogs (window class bosa_sdm_*).
using System;
using System.Text;
using System.Collections.Generic;
using System.Runtime.InteropServices;
using Accessibility;

public static class Msaa
{
    [DllImport("oleacc.dll")] static extern int AccessibleObjectFromWindow(IntPtr h, uint id, ref Guid iid, [MarshalAs(UnmanagedType.Interface)] out object o);
    [DllImport("oleacc.dll")] static extern int AccessibleChildren(IAccessible a, int start, int count, [Out, MarshalAs(UnmanagedType.LPArray, SizeParamIndex = 2)] object[] kids, out int got);
    [DllImport("oleacc.dll", CharSet = CharSet.Unicode)] static extern uint GetRoleText(uint role, StringBuilder s, uint n);

    static IAccessible Root(long hwnd)
    {
        Guid iid = typeof(IAccessible).GUID; object o;
        AccessibleObjectFromWindow(new IntPtr(hwnd), 0xFFFFFFFC, ref iid, out o);
        return o as IAccessible;
    }

    static string Safe(Func<object> f) { try { var v = f(); return v == null ? "" : v.ToString(); } catch { return ""; } }

    static List<object[]> Kids(IAccessible a)
    {
        var r = new List<object[]>();
        int n = 0; try { n = a.accChildCount; } catch { }
        if (n <= 0) return r;
        n = Math.Min(n, 200);
        var k = new object[n]; int got;
        AccessibleChildren(a, 0, n, k, out got);
        for (int i = 0; i < got; i++)
        {
            var c = k[i] as IAccessible;
            if (c != null) r.Add(new object[] { c, 0 });
            else if (k[i] != null) r.Add(new object[] { a, k[i] });
        }
        return r;
    }

    static void Walk(IAccessible a, object id, int depth, List<string> lines, List<object[]> tabs, ref int budget)
    {
        if (budget-- <= 0 || depth > 14) return;
        int state = 0; int role = 0;
        try { state = Convert.ToInt32(a.get_accState(id)); } catch { }
        try { role = Convert.ToInt32(a.get_accRole(id)); } catch { }
        if ((state & 0x8000) != 0) return; // invisible
        var sb = new StringBuilder(100); GetRoleText((uint)role, sb, 100);
        string name = Safe(() => a.get_accName(id)), value = Safe(() => a.get_accValue(id)), key = Safe(() => a.get_accKeyboardShortcut(id));
        bool noise = (role == 10 || role == 16 || role == 9 || role == 20 || role == 3) && name == "" && value == ""; // client, pane, window, grouping, scrollbar
        if (role == 3 || role == 4 || role == 6) return; // scroll bar, grip, caret
        if (!noise)
        {
            var l = new StringBuilder(new string(' ', depth * 2));
            l.Append(sb).Append(" '").Append(name.Replace("\r", " ").Replace("\n", " ")).Append("'");
            if (key != "") l.Append(" key=[").Append(key).Append("]");
            if (value != "") l.Append(" value='").Append(value).Append("'");
            if ((state & 0x10) != 0) l.Append(" [an]");
            if ((state & 0x20) != 0) l.Append(" [unbestimmt]");
            if ((state & 0x2) != 0) l.Append(" [gewählt]");
            if ((state & 0x1) != 0) l.Append(" (deaktiviert)");
            lines.Add(l.ToString());
        }
        if (role == 37 && tabs != null) tabs.Add(new object[] { a, id, name });
        if (!(id is int && (int)id == 0)) return;
        int shown = 0; int cap = role == 33 ? 45 : 200;
        foreach (var c in Kids(a))
        {
            if (shown++ >= cap) { lines.Add(new string(' ', depth * 2 + 2) + "... (weitere Einträge)"); break; }
            Walk((IAccessible)c[0], c[1], depth + 1, lines, tabs, ref budget);
        }
    }

    static IAccessible Find(IAccessible a, object id, int role, string name, int depth)
    {
        try { if (Convert.ToInt32(a.get_accRole(id)) == role && Safe(() => a.get_accName(id)) == name && (Convert.ToInt32(a.get_accState(id)) & 0x8000) == 0) return a; } catch { }
        if (depth > 10 || !(id is int && (int)id == 0)) return null;
        foreach (var k in Kids(a)) { var r = Find((IAccessible)k[0], k[1], role, name, depth + 1); if (r != null) return r; }
        return null;
    }

    public static string[] Dump(long hwnd)
    {
        var lines = new List<string>(); var tabs = new List<object[]>(); int budget = 900;
        var root = Root(hwnd);
        if (root == null) return new[] { "(kein MSAA-Objekt)" };
        Walk(root, 0, 0, lines, tabs, ref budget);
        for (int i = 0; i < tabs.Count; i++)
        {
            try { ((IAccessible)tabs[i][0]).accDoDefaultAction(tabs[i][1]); } catch { continue; }
            System.Threading.Thread.Sleep(700);
            lines.Add("--- Registerkarte '" + tabs[i][2] + "'");
            budget = 900;
            Walk(Root(hwnd), 0, 0, lines, null, ref budget);
        }
        if (tabs.Count > 0 && tabs[0][2].ToString() == "Zahlen")
        {
            try { ((IAccessible)tabs[0][0]).accDoDefaultAction(tabs[0][1]); } catch { }
            System.Threading.Thread.Sleep(500);
            var list = Find(Root(hwnd), 0, 33, "Kategorie:", 0);
            if (list != null) foreach (var k in Kids(list))
            {
                var a = (IAccessible)k[0]; var id = k[1];
                string n = Safe(() => a.get_accName(id));
                if (n == "") continue;
                try { a.accSelect(3, id); } catch { try { a.accDoDefaultAction(id); } catch { continue; } }
                System.Threading.Thread.Sleep(400);
                lines.Add("--- Zahlenkategorie '" + n + "'");
                budget = 300;
                Walk(Root(hwnd), 0, 0, lines, null, ref budget);
            }
        }
        return lines.ToArray();
    }
}
