using System;
using System.IO;
using System.Text;
using System.Drawing;
using System.Linq;
using System.Windows.Forms;
using System.Diagnostics;
using System.Runtime.InteropServices;
using System.Collections.Generic;
using System.Web.Script.Serialization;
using Microsoft.Web.WebView2.Core;
using Microsoft.Web.WebView2.WinForms;
using Map=System.Collections.Generic.Dictionary<string,object>;

partial class Studio : Form {
    static JavaScriptSerializer json = new JavaScriptSerializer{MaxJsonLength=2000000,RecursionLimit=28};
    static string root, html, state;
    static string Str(Map m,string key) {object v;return m.TryGetValue(key,out v)? v as string??"":"";}
    static int Num(Map m,string key,int fallback) {object v;return m.TryGetValue(key,out v)&&v is int?(int)v:fallback;}
    static string Read(string path,int limit) {
        if(new FileInfo(path).Length>limit)throw new Exception("Arquivo muito grande.");
        return File.ReadAllText(path,Encoding.UTF8);
    }
    static bool Safe(string link) {
        Uri uri;
        return link.Length<=2048 && Uri.TryCreate(link,UriKind.Absolute,out uri) && uri.Scheme=="https" && uri.UserInfo=="" && uri.Host!="" && !link.Any(Char.IsControl);
    }
    static void Open(string url){
        if(!Safe(url) && !(Path.IsPathRooted(url)&&File.Exists(url)&&AllowedFile(url)))
            throw new Exception("Confira o endereço HTTPS ou a localização do material.");
        Process.Start(new ProcessStartInfo(url){UseShellExecute=true});
    }
    static void OpenOpera(string url) {
        if(!Safe(url))throw new Exception("Use um endereço HTTPS válido.");
        var uri=new Uri(url);
        var path=Path.Combine(Environment.GetFolderPath(Environment.SpecialFolder.LocalApplicationData),"Programs","Opera GX","opera.exe");
        if(!File.Exists(path))throw new Exception("Opera GX não encontrado na instalação padrão.");
        Process.Start(new ProcessStartInfo(path,"--new-window \""+uri.AbsoluteUri+"\""){UseShellExecute=false});
    }
    static void Save(string path,string value,bool migrate) {
        if(Encoding.UTF8.GetByteCount(value)>1500000)throw new Exception("O perfil atingiu o limite de tamanho.");
        var temp=path+".tmp";
        File.WriteAllText(temp,value,new UTF8Encoding(false));
        // Use the same atomic replace to save the original, before changing schemas.
        var backup=migrate?Path.Combine(Path.GetDirectoryName(path),"studio-before-catalog-"+DateTime.UtcNow.ToString("yyyyMMdd-HHmmss-fff")+".json"):null;
        if(File.Exists(path))File.Replace(temp,path,backup);else File.Move(temp,path);
    }
    WebView2 view=new WebView2{Dock=DockStyle.Fill};
    Dictionary<string,Tile> tiles=new Dictionary<string,Tile>();
    CoreWebView2Environment env,webEnv;
    bool ready,quitting,game,locked,legacy,customFocus;
    string gameScreen="";
    bool ShouldShow(Form item){
        return !game||(gameScreen!=""&&!String.Equals(Screen.FromRectangle(item.Bounds).DeviceName,gameScreen,StringComparison.OrdinalIgnoreCase));
    }
    void GameMode(bool active,string device){
        if(game==active&&gameScreen==device)return;
        game=active;gameScreen=device;
        if(owner==null){
            foreach(var a in apps.Values)a.GameMode(active,device);
            if(board!=null&&board.IsReady)board.Visible=ShouldShow(board);
        }
        foreach(var button in launchers.Values)button.Visible=ShouldShow(button);
        foreach(var tile in tiles.Values)tile.Visible=ShouldShow(tile);
    }
    int testOpened,testMounts;
    void FocusVisibility(){
        bool active=tiles.Values.Any(t=>t.FocusReady);
        if(customFocus==active)return;
        customFocus=active;
        Console.WriteLine(json.Serialize(new{op="focus-widget",on=active}));
    }
    string page,clock="{}";
    static bool test;
    [DllImport("user32.dll")] static extern bool SetProcessDPIAware();
    [STAThread] static void Main(string[] args) {
        if(args.Length==1 && args[0]=="--write-icons"){
            foreach(var key in new[]{"library","study","widgets"})
                using(var icon=AppIcon(key))
                using(var file=File.Create(Path.Combine(AppDomain.CurrentDomain.BaseDirectory,key+".ico")))
                    icon.Save(file);
            return;
        }
        if(args.Length!=2)return;
        SetProcessDPIAware();
        Console.SetIn(new StreamReader(Console.OpenStandardInput(),new UTF8Encoding(false)));
        Console.SetOut(new StreamWriter(Console.OpenStandardOutput(),new UTF8Encoding(false)){AutoFlush=true});
        root=Path.GetFullPath(args[0]);
        test=args[1]=="test" && Path.GetFileName(root)=="studio-test";
        if(args[1]=="test"&&!test)return;
        Directory.CreateDirectory(root);
        state=Path.Combine(root,"studio.json");
        using(var reader=new StreamReader(typeof(Studio).Assembly.GetManifestResourceStream("index.html")))html=reader.ReadToEnd();
        Application.EnableVisualStyles();
        Application.SetCompatibleTextRenderingDefault(false);
        var form=new Studio();
        form.page=args[1];
        form.Text="Widgets · WindowsOS";
        form.Icon=Icon.ExtractAssociatedIcon(Application.ExecutablePath);
        form.BackColor=Color.FromArgb(17,19,26);
        form.MinimumSize=new Size(710,510);
        form.Size=new Size(Math.Min(1250,Screen.PrimaryScreen.WorkingArea.Width),Math.Min(900,Screen.PrimaryScreen.WorkingArea.Height));
        form.StartPosition=FormStartPosition.CenterScreen;
        form.Controls.Add(form.view);
        form.SetupWindow("widgets");
        form.Deactivate+=(s,e)=>{if(!form.quitting&&!form.IsDisposed&&!form.Bounds.Contains(Cursor.Position))form.Post(new{op="deactivated"});};
        form.FormClosed+=(s,e)=>Application.ExitThread();
        var handle=form.Handle;
        form.BeginInvoke(new Action(form.Start));
        Application.Run();
    }
    async void Start(){
        try{
            env=owner==null?await CoreWebView2Environment.CreateAsync(null,Path.Combine(root,"studio-runtime")):owner.env;
            var childHandle=view.Handle;
            await Init(view,env,false);
            if(test)view.CoreWebView2.NavigationCompleted+=(s,e)=>Console.WriteLine("nav "+e.IsSuccess+" "+e.WebErrorStatus);
            view.CoreWebView2.WebMessageReceived+=(s,e)=>{try{HandleMsg(json.Deserialize<Map>(e.WebMessageAsJson));}catch(Exception ex){Error(ex.Message);}};
            view.CoreWebView2.NavigateToString(html);
            if(!test && owner==null)await System.Threading.Tasks.Task.Run(()=>{
                try{string line;while((line=Console.ReadLine())!=null){
                    var l=line;BeginInvoke(new Action(()=>Receive(l)));
                }}catch{}
                try{BeginInvoke(new Action(()=>{quitting=true;Close();}));}catch{}
            });
        }catch(Exception ex){Fail(ex.Message);}
    }
    void Fail(string why){
        if(test)Console.WriteLine("FAIL "+why);else MessageBox.Show("Confira o Microsoft Edge WebView2 Runtime.\n"+why,"WindowsOS");
        Environment.Exit(1);
    }
    static async System.Threading.Tasks.Task Init(WebView2 v,CoreWebView2Environment environment,bool remote){
        await v.EnsureCoreWebView2Async(environment);
        var core=v.CoreWebView2;
        var set=core.Settings;
        if(!remote)set.IsZoomControlEnabled=false;
        set.AreDevToolsEnabled=false;set.AreHostObjectsAllowed=false;set.IsWebMessageEnabled=!remote;
        set.AreDefaultContextMenusEnabled=false;set.IsStatusBarEnabled=false;
        core.NewWindowRequested+=(s,e)=>e.Handled=true;
        core.PermissionRequested+=(s,e)=>e.State=CoreWebView2PermissionState.Deny;
        core.DownloadStarting+=(s,e)=>e.Cancel=true;
        bool initial=true;
        core.NavigationStarting+=(s,e)=>{
            if(remote ? !Safe(e.Uri) : !initial)e.Cancel=true;
            initial=false;
        };
        core.LaunchingExternalUriScheme+=(s,e)=>e.Cancel=true;
    }
    void Post(object o){if(ready)view.CoreWebView2.PostWebMessageAsJson(json.Serialize(o));}
    void Error(string why){Post(new{op="error",text=why});}
    void Receive(string line){
        try{
            var m=json.Deserialize<Map>(line);
            string op=Str(m,"op");
            if(op=="open"){
                OpenApp(Str(m,"page"));
            }else if(op=="clock"){
                clock=line;
                foreach(var app in apps.Values){app.clock=line;app.Post(m);}
                GameMode((bool)m["game"],Str(m,"gameScreen"));
                foreach(var t in tiles.Values) t.Clock(clock);
            }
            if(op=="feed"||op=="art"){if(board!=null)board.UpdateBoard(line);return;}
            if(op=="study"&&apps.ContainsKey("study")){apps["study"].Post(m);return;}
            if(ready&&op!="open")view.CoreWebView2.PostWebMessageAsJson(line);
        }catch(Exception ex){Error(ex.Message);}
    }
    void HandleMsg(Map m){
        string op=Str(m,"op"),id=Str(m,"id"),path=Str(m,"path");
        switch(op){
        case "ready":
            if(ready)return;
            ready=true;
            var data=owner!=null?owner.current:!test&&File.Exists(state)?Read(state,1500000):"";
            current=data;
            legacy=data!=""&&!json.Deserialize<Map>(data).ContainsKey("catalog");
            Post(new{op="init",page=test&&owner==null?"test":role=="widgets"?"widgets":page,data,role});
            if(page!="background" && (owner!=null||page=="widgets")){
                Show();if(!test)Activate();
            }
            view.CoreWebView2.PostWebMessageAsJson(clock);
            break;
        case "initialized":
            if(owner==null&&page!="background"&&page!="widgets")OpenApp(page);
            break;
        case "next-screen":
            var screens=Screen.AllScreens;
            int index=(Array.FindIndex(screens,s=>s.DeviceName==(monitor==""?Screen.PrimaryScreen.DeviceName:monitor))+1)%screens.Length;
            Post(new{op="desk-change",action="screen",screen=screens[index].DeviceName,number=index+1});break;
        case "app":(owner??this).OpenApp(Str(m,"page"));break;
        case "window":
            if(Str(m,"action")=="hide"){Hide();Wide();}
            else MoveForm(this,Str(m,"action")=="resize"?17:2);
            break;
        case "watch-library":
            if(owner==null){
                var marker=Path.Combine(root,"studio-pinned");
                if(!File.Exists(marker))File.WriteAllText(marker,"1");
                if(!apps.ContainsKey("library"))OpenApp("background");
            }
            break;
        case "pin-focus":(owner??this).Post(new{op="pin-focus"});break;
        case "desk":if(owner==null)UpdateDesk(m);break;
        case "pick-cover":PickCover(m);break;
        case "pick-link":PickLink(m);break;
        case "catalog": Catalog(m);break;
        case "lock":locked=(bool)m["on"];break;
        case "save":
            if(owner!=null){owner.Post(new{op="commit",role,data=m["data"]});break;}
            var next=json.Serialize(m["data"]);
            Save(state,next,legacy);current=next;
            foreach(var app in apps.Values)app.Post(new{op="sync",data=m["data"]});
            legacy=false;
            var flag=Path.Combine(root,"studio-pinned");
            if((bool)m["pinned"])File.WriteAllText(flag,"1");else if(File.Exists(flag))File.Delete(flag);
            break;
        case "pin":
            var spec=(Map)m["spec"];
            if(tiles.ContainsKey(id)){
                var old=tiles[id];tiles.Remove(id);old.Close();FocusVisibility();
            }
            if(tiles.Count>=24)throw new Exception("Até 24 cartões personalizados podem ficar ativos.");
            var tile=new Tile(this,id,spec);
            tiles[id]=tile;
            if(test)testMounts++;
            tile.FormClosed+=(s,e)=>{
                Tile activeTile;
                if(!tiles.TryGetValue(id,out activeTile)||activeTile!=tile)return;
                tiles.Remove(id);FocusVisibility();
                if(!quitting&&!IsDisposed)Post(new{op="tile-closed",id});
            };
            if(test){tile.Opacity=0;tile.Show();}else if(ShouldShow(tile))tile.Show();
            tile.LoadContent();
            break;
        case "remove":
            if(tiles.ContainsKey(id)){
                var removed=tiles[id];tiles.Remove(id);removed.Close();FocusVisibility();
            }
            break;
        case "open":
            if(test){
                if(path.StartsWith(@"C:\Exemplos\")&&AllowedFile(path)){testOpened++;Console.WriteLine("open "+path);}
            }else Open(path);
            break;
        case "notifications":
            Process.Start(new ProcessStartInfo("ms-settings:notifications"){UseShellExecute=true});break;
        case "choose-app":
            using(var f=new OpenFileDialog{Title="Selecionar aplicativo ou atalho",Filter="Aplicativos e atalhos|*.exe;*.lnk",Multiselect=true}){
                if(f.ShowDialog(this)==DialogResult.OK)Post(new{op="apps-picked",profile=Str(m,"profile"),paths=f.FileNames});
            }break;
        case "open-app":
            if(!Path.IsPathRooted(path)||!File.Exists(path)||!new[]{".exe",".lnk"}.Contains(Path.GetExtension(path).ToLowerInvariant()))throw new Exception("O aplicativo não foi encontrado. Selecione-o novamente.");
            Process.Start(new ProcessStartInfo(path){UseShellExecute=true});break;
        case "folder":
            using(var f=new FolderBrowserDialog{Description="Escolha a pasta que contém seus cadernos do NoteCraft",ShowNewFolderButton=true}){
                if(f.ShowDialog(this)==DialogResult.OK)Post(new{op="folder",path=f.SelectedPath});
            }break;
        case "import":
            using(var f=new OpenFileDialog{Filter="Widget do WindowsOS|*.json"}){
                if(f.ShowDialog(this)!=DialogResult.OK)return;
                Post(new{op="import",text=Read(f.FileName,65536)});
            }break;
        case "copy": Clipboard.SetText(Str(m,"text"));break;
        case "export":
            using(var f=new SaveFileDialog{FileName="MeuWidget.json",Filter="Widget|*.json"}){
                if(f.ShowDialog(this)==DialogResult.OK)File.WriteAllText(f.FileName,Str(m,"text"),new UTF8Encoding(false));
            }break;
        case "list":
            var dirs=new List<object>();
            if(Directory.Exists(path)){
                string kind=Str(m,"kind");
                foreach(var dir in Directory.EnumerateDirectories(path).Take(500)){
                    var meta=Path.Combine(dir,"_node.toml");
                    if(!File.Exists(meta))continue;
                    var lines=Read(meta,65536).Split('\n').Select(x=>x.Trim()).ToArray();
                    if(!lines.Contains("kind = \""+kind+"\""))continue;
                    var title=lines.FirstOrDefault(x=>x.StartsWith("title = "));
                    dirs.Add(new{path=dir,name=title==null?Path.GetFileName(dir):title.Substring(8).Trim('"')});
                }
            }
            Post(new{op="list",kind=Str(m,"kind"),path=path,dirs=dirs});break;
        case "study":
            if(Str(m,"action")=="cli"){
                using(var picker=new OpenFileDialog{Filter="NoteCraft|notecraft-cli.exe",FileName="notecraft-cli.exe"}){
                    if(picker.ShowDialog(this)!=DialogResult.OK)return;
                    m["path"]=picker.FileName;
                }
            }
            goto case "timer";
        case "timer":case "native":case "gallery":
            Console.WriteLine(json.Serialize(m));Console.Out.Flush();break;
        case "tested":if(test)FinishTest(Str(m,"text"));break;
        }
    }

    async void FinishTest(string result){
        try{
            if(result!="OK"){Fail(result);return;}
            if(testOpened!=2||testMounts!=2)throw new Exception("Aberturas ou remontagens: "+testOpened+" / "+testMounts);
            TestCatalog();Opacity=0;Size=new Size(1260,930);Show();
            if(Environment.GetEnvironmentVariable("WINDOWSOS_WEB_TEST")=="1"){
                var sample=new Tile(this,"sample",new Map{{"title","Example"},{"type","site"},{"url","https://example.org/"}});
                sample.Opacity=0;sample.Show();sample.LoadContent();
                for(int n=0;n<100&&!sample.IsReady;n++)await System.Threading.Tasks.Task.Delay(100);
                Console.WriteLine("HTTPS preview "+sample.IsReady);
                sample.Close();
            }
            await TestDesk();
            foreach(string section in new[]{"study","focus-running","focus-light","focus-small","library","options","drafts","sidebar","create","widgets"}){
                if(section=="sidebar"){
                    MinimumSize=new Size(365,400);Size=new Size(540,820);
                    await view.CoreWebView2.ExecuteScriptAsync("catalogMessage({action:'sidebar',key:'library'})");
                }else if(section=="library"){Size=new Size(1260,930);await view.CoreWebView2.ExecuteScriptAsync("document.body.classList.remove('floating');draw('library')");}
                else if(section=="options"){
                    await view.CoreWebView2.ExecuteScriptAsync("$('.spine').dispatchEvent(new MouseEvent('contextmenu',{bubbles:true,cancelable:true}))");
                }else if(section=="focus-running"){
                    await view.CoreWebView2.ExecuteScriptAsync("handle({op:'clock',time:'32:14',status:'Foco',level:1,total:3000,sessions:1,minutes:50,profile:'Inglês'})");
                }else if(section=="focus-light"){
                    await view.CoreWebView2.ExecuteScriptAsync("p().focusTheme='light';draw('study')");
                }else if(section=="focus-small"){
                    Size=new Size(720,560);
                }else{
                    Size=new Size(1260,930);
                    await view.CoreWebView2.ExecuteScriptAsync("document.body.classList.remove('floating');draw('"+section+"')");
                }
                await System.Threading.Tasks.Task.Delay(350);
                string overflow=await view.CoreWebView2.ExecuteScriptAsync("main.scrollWidth>main.clientWidth+1");
                if(overflow=="true")throw new Exception("Conteúdo fora da tela em "+section);
                if(section=="focus-light"||section=="library"){
                    var contrast=await view.CoreWebView2.ExecuteScriptAsync("document.body.classList.contains('light-focus') && getComputedStyle(document.body).backgroundColor==='rgb(246, 247, 251)' && getComputedStyle(document.querySelector('.app-link:not(.active)')).color==='rgb(72, 84, 113)'");
                    if(contrast!="true")throw new Exception("Contraste do tema claro em "+section);
                }
                using(var f=File.Create(Path.Combine(root,section+".png")))
                    await view.CoreWebView2.CapturePreviewAsync(CoreWebView2CapturePreviewImageFormat.Png,f);
            }
            for(int n=0;n<40&&!tiles.Values.All(t=>t.IsReady);n++)await System.Threading.Tasks.Task.Delay(100);
            if(tiles.Count!=2||!tiles.Values.All(t=>t.IsReady))throw new Exception("O cartão não iniciou");
            foreach(var t in tiles.Values)await t.TestFocus();
            if(!customFocus)throw new Exception("Foco ainda não carregado");
            var focus=tiles.Values.Single(t=>t.FocusReady);
            var current=Screen.FromRectangle(focus.Bounds).DeviceName;
            GameMode(true,current);
            if(focus.Visible)throw new Exception("Cartão na tela do jogo");
            var other=Screen.AllScreens.FirstOrDefault(s=>s.DeviceName!=current);
            if(other!=null){
                GameMode(true,other.DeviceName);
                if(!focus.Visible)throw new Exception("Cartão fora da tela do jogo");
            }
            GameMode(true,"");
            if(focus.Visible)throw new Exception("Suspender em todos os monitores");
            GameMode(false,"");
            if(!focus.Visible)throw new Exception("Retomar após o jogo");

            focus.Close();
            if(customFocus)throw new Exception("Foco clássico não restaurado");
            Console.WriteLine("OK");
            Environment.Exit(0);
        }catch(Exception e){Fail(e.Message);}
    }
    class Tile:Form{
        Studio host;
        string id,url;
        Map spec;
        WebView2 content=new WebView2{Dock=DockStyle.Fill};
        bool remote,loaded;
        public bool IsReady{get{return loaded;}}
        public bool FocusReady{get;private set;}
        [DllImport("user32.dll")] static extern bool SetWindowPos(IntPtr h,IntPtr after,int x,int y,int w,int height,uint flags);
        [DllImport("user32.dll")] static extern bool ReleaseCapture();
        [DllImport("user32.dll")] static extern IntPtr SendMessage(IntPtr h,int msg,IntPtr w,IntPtr l);
        protected override bool ShowWithoutActivation {get{return true;}}
        protected override CreateParams CreateParams{get{var cp=base.CreateParams;cp.ExStyle|=0x80;return cp;}}
        protected override void OnShown(EventArgs e){base.OnShown(e);Lower();}
        [DllImport("user32.dll")]static extern IntPtr GetTopWindow(IntPtr parent);
        [DllImport("user32.dll")]static extern IntPtr GetWindow(IntPtr hwnd,int cmd);
        [DllImport("user32.dll",CharSet=CharSet.Unicode)]static extern IntPtr FindWindowEx(IntPtr parent,IntPtr after,string name,string title);
        [DllImport("user32.dll")]static extern int GetWindowLong(IntPtr hwnd,int index);
        public void Lower(){
            IntPtr prior=new IntPtr(1),win=GetTopWindow(IntPtr.Zero);
            for(int n=0;n<2048&&win!=IntPtr.Zero;n++,win=GetWindow(win,2)){
                if(FindWindowEx(win,IntPtr.Zero,"SHELLDLL_DefView",null)!=IntPtr.Zero){
                    SetWindowPos(Handle,prior,0,0,0,0,19);return;
                }
                if(win!=Handle&&(GetWindowLong(win,-20)&8)==0)prior=win;
            }
            SetWindowPos(Handle,new IntPtr(1),0,0,0,0,19);
        }
        void Drag(int hit){
            if(host.locked)return;
            ReleaseCapture();SendMessage(Handle,0xA1,new IntPtr(hit),IntPtr.Zero);
            host.Post(new{op="bounds",id=id,x=Left,y=Top,w=Width,h=Height});Lower();
        }
        public Tile(Studio owner,string key,Map m){
            host=owner;id=key;spec=m;url=Str(m,"url");remote=Str(m,"type")=="site";
            if(remote&&!Safe(url))throw new Exception("Use um endereço HTTPS.");
            Text=Str(m,"title");ShowInTaskbar=false;FormBorderStyle=FormBorderStyle.None;
            BackColor=Color.FromArgb(26,29,39);
            StartPosition=FormStartPosition.Manual;
            MinimumSize=new Size(222,148);
            int i=host.tiles.Count;
            var a=Screen.PrimaryScreen.WorkingArea;
            var box=new Rectangle(Num(m,"x",a.Left+24+32*i),Num(m,"y",a.Top+58+32*i),Math.Min(1600,Num(m,"w",340)),Math.Min(1300,Num(m,"h",245)));
            a=Screen.FromRectangle(box).WorkingArea;
            box.Width=Math.Max(222,Math.Min(box.Width,a.Width));box.Height=Math.Max(148,Math.Min(box.Height,a.Height));
            box.X=Math.Min(a.Right-box.Width,Math.Max(a.Left,box.X));box.Y=Math.Min(a.Bottom-box.Height,Math.Max(a.Top,box.Y));
            Bounds=box;
            if(Str(m,"type")=="board"){
                MinimumSize=Size.Empty;
                Bounds=host.WorkArea();
                Region=new Region(Rectangle.Empty);
                Controls.Add(content);
                Deactivate+=(s,e)=>{if(!IsDisposed&&IsHandleCreated)Lower();};
                return;
            }
            Round(this,20);
            SizeChanged+=(s,e)=>Round(this,20);
            var bar=new Panel{Dock=DockStyle.Top,Height=34};
            var name=new Label{Dock=DockStyle.Fill,Text="  ⠿  "+Text,AutoEllipsis=true,TextAlign=ContentAlignment.MiddleLeft,ForeColor=Color.White,Font=new Font("Segoe UI",10,FontStyle.Bold),Cursor=Cursors.SizeAll};
            name.MouseDown+=(s,e)=>{if(e.Button==MouseButtons.Left)Drag(2);};
            var edit=new Label{Text="•••",Width=38,ForeColor=Color.LightSteelBlue,Dock=DockStyle.Right,TextAlign=ContentAlignment.MiddleCenter,Cursor=Cursors.Hand};
            edit.Click+=(s,e)=>{host.Wide();host.Show();host.Activate();host.Post(new{op="edit",id=id});};
            var grip=new Label{Text="◢",Width=24,ForeColor=Color.Gray,Dock=DockStyle.Right,TextAlign=ContentAlignment.MiddleCenter,Cursor=Cursors.SizeNESW};
            grip.MouseDown+=(s,e)=>{if(e.Button==MouseButtons.Left)Drag(14);};
            bar.Controls.Add(name);bar.Controls.Add(edit);bar.Controls.Add(grip);
            Controls.Add(content);Controls.Add(bar);
            bar.Height=0;
            var hover=new Timer{Interval=125};
            hover.Tick+=(s,e)=>{
                var pt=PointToClient(Cursor.Position);
                bar.Height=ClientRectangle.Contains(pt)&&pt.Y<(bar.Height==0?12:36)?34:0;
            };
            hover.Start();FormClosed+=(s,e)=>hover.Dispose();
            Deactivate+=(s,e)=>{if(!IsDisposed&&IsHandleCreated)Lower();};
        }
        public void UpdateBoard(string line){if(loaded&&!IsDisposed)content.CoreWebView2.PostWebMessageAsJson(line);}
        public CoreWebView2 Core{get{return content.CoreWebView2;}}
        public void Clock(string line){
            if(loaded&&!remote&&Str(spec,"type")=="foco")content.CoreWebView2.PostWebMessageAsJson(line);
        }
        public async System.Threading.Tasks.Task TestFocus(){
            if(!test||Str(spec,"type")!="foco")return;
            Clock(json.Serialize(new{op="clock",time="32:14",status="Foco",profile="Inglês",level=1,total=3000,task="Revisar o capítulo 3 e fazer os exercícios"}));
            foreach(int width in new[]{340,255,222}){
                Size=new Size(width,width==340?254:width==255?190:148);
                await System.Threading.Tasks.Task.Delay(250);
                var core=content.CoreWebView2;
                using(var f=File.Create(Path.Combine(root,"widget-"+width+".png")))
                    await core.CapturePreviewAsync(CoreWebView2CapturePreviewImageFormat.Png,f);
                string check=await core.ExecuteScriptAsync("$('#time').textContent==='32:14' && !!$('[data-a=add]') && main.scrollWidth<=main.clientWidth+1 && main.scrollHeight<=main.clientHeight+1");
                if(check!="true")throw new Exception("Revise o cartão de foco com largura de "+width);
            }
        }
        public async void LoadContent(){
            try{
                if(remote&&host.webEnv==null)host.webEnv=await CoreWebView2Environment.CreateAsync(null,Path.Combine(root,"sites-runtime"));
                if(IsDisposed)return;
                var handle=content.Handle;
                await Init(content,remote?host.webEnv:host.env,remote);
                if(IsDisposed)return;
                var core=content.CoreWebView2;
                if(remote){
                    core.NavigationCompleted+=(s,e)=>{loaded=e.IsSuccess;if(!e.IsSuccess&&!IsDisposed)host.Error("O site não carregou. Use Abrir no navegador.");};
                    core.Navigate(url);
                }else{
                    core.ProcessFailed+=(s,e)=>{
                        if(e.ProcessFailedKind==CoreWebView2ProcessFailedKind.RenderProcessExited&&!IsDisposed)Close();
                    };
                    core.WebMessageReceived+=(s,e)=>{
                        try{
                            var m=json.Deserialize<Map>(e.WebMessageAsJson);
                            if(Str(spec,"type")=="board"&&Str(m,"op")!="ready"){host.BoardEvent(m);return;}
                            switch(Str(m,"op")){
                            case "ready":loaded=true;core.PostWebMessageAsJson(json.Serialize(new{op="tile",spec=spec}));Clock(host.clock);break;
                            case "focus-ready":
                                if(!IsDisposed&&Str(spec,"type")=="foco"){FocusReady=true;host.FocusVisibility();}
                                break;
                            case "level":if(Str(spec,"type")=="foco"){
                                if(host.apps.ContainsKey("study"))host.apps["study"].Post(m);else host.Post(m);
                            }break;
                            case "quick":
                                if(Str(m,"target")=="study"||Str(m,"target")=="library")host.OpenApp(Str(m,"target"));
                                else host.Post(m);break;
                            case "link":if(Str(spec,"type")=="opera")OpenOpera(url);else Open(url);break;
                            case "check":host.Post(new{op="check",id=id,n=Num(m,"n",-1)});break;
                            case "timer":case "native":host.HandleMsg(m);break;
                            }
                        }catch(Exception ex){host.Error(ex.Message);}
                    };
                    core.NavigateToString(html);
                }
            }catch(Exception ex){if(!IsDisposed){host.Error(ex.Message);Close();}}
        }
    }
}
