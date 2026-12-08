"""Minimal LLDB summary helpers for GNU libstdc++ containers compiled by g++-14."""
import lldb

def libstdcxx_string_summary(valobj, _internal_dict):
    try:
        ptr = valobj.GetChildMemberWithName('_M_dataplus').GetChildMemberWithName('_M_p')
        length = valobj.GetChildMemberWithName('_M_string_length').GetValueAsUnsigned(0)
        if not ptr or length > 4096:
            return f"<std::string len={length}>"
        error = lldb.SBError()
        data = valobj.GetProcess().ReadMemory(ptr.GetValueAsUnsigned(0), length, error)
        if error.Success():
            return repr(data.decode('utf-8', errors='replace'))
    except Exception:
        pass
    return "<std::string>"

def __lldb_init_module(debugger, _internal_dict):
    debugger.HandleCommand(
        'type summary add -x "^std::__cxx11::basic_string<char" -F lldb-libstdcxx.libstdcxx_string_summary'
    )
