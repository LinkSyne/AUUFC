#define WIN32_LEAN_AND_MEAN
#define NOMINMAX
#include <windows.h>
#include <appmodel.h>
#include <shellapi.h>
#include <algorithm>
#include <string>
#include <vector>

static constexpr auto key = L"Software\\AUUFC";
static constexpr auto family = L"OpenAI.Codex_2p2nqsd0c76g0";
static constexpr auto eventName = L"Local\\AUUFC.Stop.1";
static HANDLE stopEvent;

extern "C" int begin_instance(int watcher) {
    auto lock = CreateMutexW(nullptr, FALSE, watcher ? L"Local\\AUUFC.Watch.1" : L"Local\\AUUFC.Window.1");
    if (!lock) return 0;
    if (GetLastError() == ERROR_ALREADY_EXISTS) {
        CloseHandle(lock);
        if (!watcher) {
            auto window = FindWindowW(nullptr, L"AUUFC");
            if (window) {
                if (IsIconic(window)) ShowWindowAsync(window, SW_RESTORE);
                SetForegroundWindow(window);
            }
        }
        return 0;
    }
    stopEvent = CreateEventW(nullptr, TRUE, FALSE, eventName);
    return stopEvent != nullptr;
}

extern "C" void stop_instances() {
    auto e = OpenEventW(EVENT_MODIFY_STATE, FALSE, eventName);
    if (!e) return;
    SetEvent(e);
    CloseHandle(e);
    for (int i = 0; i < 100; ++i) {
        auto handle = OpenEventW(SYNCHRONIZE, FALSE, eventName);
        if (!handle) break;
        CloseHandle(handle);
        Sleep(50);
    }
}

extern "C" int stopping(DWORD timeout) {
    return WaitForSingleObject(stopEvent, timeout) != WAIT_TIMEOUT;
}

extern "C" int read_profiles(wchar_t* buffer, DWORD capacity) {
    DWORD bytes = capacity * sizeof(wchar_t);
    auto status = RegGetValueW(HKEY_CURRENT_USER, key, L"Profiles", RRF_RT_REG_SZ, nullptr, buffer, &bytes);
    if (status == ERROR_FILE_NOT_FOUND || status == ERROR_PATH_NOT_FOUND) return 0;
    return status == ERROR_SUCCESS ? 1 : -1;
}

extern "C" int write_profiles(const wchar_t* json, DWORD length) {
    return RegSetKeyValueW(HKEY_CURRENT_USER, key, L"Profiles", REG_SZ, json, length * sizeof(wchar_t)) == ERROR_SUCCESS;
}

extern "C" int open_url(const wchar_t* url) {
    return reinterpret_cast<INT_PTR>(ShellExecuteW(nullptr, L"open", url, nullptr, nullptr, SW_SHOWNORMAL)) > 32;
}

struct Desktop {
    DWORD pid;
    HWND window;
    std::wstring path;
};

static bool exists(const std::wstring& path) {
    auto attr = GetFileAttributesW(path.c_str());
    return attr != INVALID_FILE_ATTRIBUTES && !(attr & FILE_ATTRIBUTE_DIRECTORY);
}

static BOOL CALLBACK inspect(HWND window, LPARAM data) {
    if (!IsWindowVisible(window) || GetWindow(window, GW_OWNER)) return TRUE;
    wchar_t cls[128]{};
    GetClassNameW(window, cls, 128);
    if (wcsncmp(cls, L"Chrome_WidgetWin_", 17) != 0) return TRUE;
    DWORD pid = 0;
    GetWindowThreadProcessId(window, &pid);
    auto process = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, FALSE, pid);
    if (!process) return TRUE;
    DWORD size = 4096;
    wchar_t path[4096]{};
    bool valid = QueryFullProcessImageNameW(process, 0, path, &size) != 0;
    CloseHandle(process);
    if (!valid) return TRUE;
    std::wstring full(path);
    auto pos = full.find_last_of(L'\\');
    if (pos == std::wstring::npos) return TRUE;
    auto name = full.substr(pos + 1);
    if (_wcsicmp(name.c_str(), L"Codex.exe") && _wcsicmp(name.c_str(), L"ChatGPT.exe")) return TRUE;
    if (full.find(L"\\OpenAI.Codex_") == std::wstring::npos &&
        (_wcsicmp(name.c_str(), L"Codex.exe") || !exists(full.substr(0, pos) + L"\\resources\\app.asar"))) return TRUE;
    auto& list = *reinterpret_cast<std::vector<Desktop>*>(data);
    list.push_back({pid, window, full});
    return TRUE;
}

static std::vector<Desktop> desktops() {
    std::vector<Desktop> list;
    EnumWindows(inspect, reinterpret_cast<LPARAM>(&list));
    return list;
}

extern "C" DWORD desktop_pids(DWORD* output, DWORD capacity) {
    DWORD n = 0;
    for (const auto& item : desktops()) {
        if (n < capacity && std::find(output, output + n, item.pid) == output + n) output[n++] = item.pid;
    }
    return n;
}

extern "C" int focus_desktop(DWORD pid) {
    for (const auto& item : desktops()) {
        if (item.pid != pid) continue;
        if (IsIconic(item.window)) ShowWindowAsync(item.window, SW_RESTORE);
        if (SetForegroundWindow(item.window)) return 1;
        FlashWindow(item.window, TRUE);
        return 2;
    }
    return 0;
}

extern "C" ULONGLONG process_start(DWORD pid) {
    HANDLE p = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, FALSE, pid);
    if (!p) return 0;
    FILETIME creation{}, exitTime{}, kernel{}, user{};
    GetProcessTimes(p, &creation, &exitTime, &kernel, &user);
    CloseHandle(p);
    return (static_cast<ULONGLONG>(creation.dwHighDateTime) << 32) | creation.dwLowDateTime;
}

extern "C" int desktop_path(wchar_t* path, DWORD capacity) {
    auto list = desktops();
    if (!list.empty()) return wcscpy_s(path, capacity, list.front().path.c_str()) == 0;
    UINT32 count = 0, length = 0;
    if (GetPackagesByPackageFamily(family, &count, nullptr, &length, nullptr) != ERROR_INSUFFICIENT_BUFFER) return 0;
    std::vector<PWSTR> names(count);
    std::vector<wchar_t> storage(length);
    if (GetPackagesByPackageFamily(family, &count, names.data(), &length, storage.data()) != ERROR_SUCCESS) return 0;
    for (UINT32 i = 0; i < count; ++i) {
        wchar_t base[4096]{};
        UINT32 len = 4096;
        if (GetPackagePathByFullName(names[i], &len, base) != ERROR_SUCCESS) continue;
        for (auto exe : {L"\\app\\ChatGPT.exe", L"\\app\\Codex.exe"}) {
            auto full = std::wstring(base) + exe;
            if (exists(full)) return wcscpy_s(path, capacity, full.c_str()) == 0;
        }
    }
    return 0;
}

extern "C" void watch_desktop() {
    wchar_t path[4096]{};
    if (!GetModuleFileNameW(nullptr, path, 4096)) return;
    std::vector<DWORD> previous;
    do {
        std::vector<DWORD> current;
        bool launch = false;
        for (const auto& item : desktops()) {
            current.push_back(item.pid);
            if (std::find(previous.begin(), previous.end(), item.pid) == previous.end()) launch = true;
        }
        if (launch) {
            std::wstring args = L"\"" + std::wstring(path) + L"\" --auto";
            STARTUPINFOW startup{};
            startup.cb = sizeof(startup);
            PROCESS_INFORMATION info{};
            if (CreateProcessW(path, args.data(), nullptr, nullptr, FALSE, CREATE_NO_WINDOW, nullptr, nullptr, &startup, &info)) {
                CloseHandle(info.hProcess);
                CloseHandle(info.hThread);
            }
        }
        previous.swap(current);
    } while (!stopping(1200));
}
