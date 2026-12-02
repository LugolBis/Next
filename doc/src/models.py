from dataclasses import dataclass, field


@dataclass
class ParamSpec:
    name: str
    type: str = "STRING"
    required: bool = True
    default: str | None = None
    description: str = ""
    variable_list: bool = False
    expression: bool = False


@dataclass
class SlotSpec:
    name: str
    label: str
    description: str = ""


@dataclass
class ServiceSpec:
    id: str
    class_name: str = ""
    display_name: str = ""
    description: str = ""
    kdoc: str = ""
    parameters: list = field(default_factory=list)
    required_permissions: list = field(default_factory=list)
    requires_foreground: bool = False
    slots: list = field(default_factory=list)
    has_output: bool = False
    source_file: str = ""
